"""Parse linear combinations of real, synchronized HDF5 signals without executing code."""
import json
import math
from pathlib import Path
import re

import h5py
import numpy as np


_TOKEN = re.compile(
    r'(?P<number>(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?)'
    r'|(?P<key>[^\W\d]\w*)|(?P<quoted>"(?:[^"\\]|\\.)*")|(?P<op>[-+*/()])'
)


def _tokens(text):
    if not isinstance(text, str) or not text.strip():
        raise ValueError("Enter a formula using the keys in your files.")
    if len(text) > 512:
        raise ValueError("Use a formula up to 512 characters.")
    pos = 0
    tokens = []
    while pos < len(text):
        if text[pos].isspace():
            pos += 1
            continue
        token = _TOKEN.match(text, pos)
        if not token:
            raise ValueError(f'Check character {pos+1}. Use double quotes around unusual key names.')
        kind, value = token.lastgroup, token.group()
        if kind == "quoted":
            try:
                value = json.loads(value)
            except ValueError:
                raise ValueError("Invalid quoted key name.") from None
            kind = "key"
        if kind == "key" and (not value or "/" in value or "\0" in value or value == "exp_config"):
            raise ValueError("Use a top-level signal key.")
        if tokens and tokens[-1][0] == "number" and (kind == "key" or value == "("):
            tokens.append(("op", "*"))
        tokens.append((kind, value))
        pos = token.end()
    if len(tokens) > 128:
        raise ValueError("Please simplify the formula (128 tokens maximum).")
    return tokens + [("end", "")]


def coefficients(expression):
    """Reduce linear arithmetic to channel weights. Retain zero weights for validation."""
    tokens = iter(_tokens(expression))
    current = next(tokens)

    def advance():
        nonlocal current
        previous = current
        current = next(tokens)
        return previous

    def operator(*ops):
        return current[0] == "op" and current[1] in ops

    def scale(value, factor):
        if isinstance(value, dict):
            return {k: v*factor for k, v in value.items()}
        return value*factor

    def atom():
        if operator("+", "-"):
            sign = advance()[1]
            return scale(atom(), -1. if sign == "-" else 1.)
        if operator("("):
            advance()
            result = add()
            if not operator(")"):
                raise ValueError("Missing closing parenthesis.")
            advance()
            return result
        if current[0] == "key":
            return {advance()[1]: 1.}
        if current[0] == "number":
            number = float(advance()[1])
            if not math.isfinite(number):
                raise ValueError("Coefficients must be finite.")
            return number
        raise ValueError("Expected a key, a number or a parenthesized formula.")

    def product():
        left = atom()
        while operator("*", "/"):
            op = advance()[1]
            right = atom()
            if op == "/":
                if isinstance(right, dict) or right == 0:
                    raise ValueError("Divide only by a nonzero number.")
                left = scale(left, 1./right)
            elif isinstance(right, dict):
                if isinstance(left, dict):
                    raise ValueError("Multiply signals by numbers only, e.g. 2*X.")
                left = scale(right, left)
            else:
                left = scale(left, right)
        return left

    def add():
        left = product()
        while operator("+", "-"):
            op = advance()[1]
            right = product()
            if op == "-":
                right = scale(right, -1.)
            if isinstance(left, dict) != isinstance(right, dict):
                raise ValueError("Add or subtract signals, e.g. X + 2Y. Use numbers as weights.")
            if isinstance(left, dict):
                for key, weight in right.items():
                    left[key] = left.get(key, 0.) + weight
            else:
                left += right
        return left

    result = add()
    if current[0] != "end":
        raise ValueError("Check parentheses and operators between keys.")
    if not isinstance(result, dict):
        raise ValueError("Include at least one signal key.")
    if not all(math.isfinite(v) for v in result.values()):
        raise ValueError("Coefficients must be finite.")
    return result


def signals(files, expression):
    weights = coefficients(expression)
    for path in files:
        filename = Path(path).name
        with h5py.File(path, "r") as f:
            sr = float(f.attrs["sampling_rate"])
            if not 0 < sr < np.inf:
                raise ValueError(f"{filename} has no valid sampling rate.")
            result = None
            for key, weight in weights.items():
                data = f.get(key)
                if (not isinstance(data, h5py.Dataset) or data.ndim != 1
                        or data.size < 2 or data.dtype.kind not in "iuf"):
                    raise ValueError(f'{filename} has no usable signal "{key}". Check spelling and case.')
                if result is None:
                    result = np.zeros(data.shape, dtype=np.float64)
                elif result.shape != data.shape:
                    raise ValueError(f'{filename}: "{key}" has a different sample count.')
                result += weight * np.asarray(data[:], dtype=np.float64)
            if not np.isfinite(result).all():
                raise ValueError(f"{filename}: check signal values and formula weights.")
        yield sr, result, f"{filename} / {expression}"
