"""Full-resolution spectrum measurements and shared-axis viewport history."""

import copy

import numpy as np


def ordered_range(bounds):
    """Validate and order a pair of finite axis coordinates."""
    values = np.asarray(bounds, dtype=float)
    if values.shape != (2,) or not np.all(np.isfinite(values)):
        raise ValueError("Choose two finite region bounds.")
    lower, upper = sorted(values.tolist())
    if upper <= lower:
        raise ValueError("The region must have a positive width.")
    return [lower, upper]


def drawn_region(relayout_data):
    """Read a new drag-drawn rectangle, ignoring application-owned overlays."""
    for shape in reversed((relayout_data or {}).get("shapes", [])):
        if shape.get("type") == "rect" and not shape.get("name"):
            try:
                return ordered_range([shape["x0"], shape["x1"]])
            except (KeyError, TypeError, ValueError):
                return None
    return None


def selected_region(selection_data):
    """Read the frequency interval from a direct Plotly box selection."""
    bounds = (selection_data or {}).get("range", {}).get("x")
    if bounds is None:
        return None
    try:
        return ordered_range(bounds)
    except (TypeError, ValueError):
        return None


def analysis_regions_for_view(state, tab):
    """Keep real and magnitude selections independent."""
    return (state or {}).get("views", {}).get(tab, {})


def axis_range(relayout_data, axis="xaxis"):
    """Handle both Plotly representations of a zoom/pan event."""
    data = relayout_data or {}
    bounds = data.get(f"{axis}.range")
    if bounds is None and all(key in data for key in (f"{axis}.range[0]", f"{axis}.range[1]")):
        bounds = [data[f"{axis}.range[0]"], data[f"{axis}.range[1]"]]
    if bounds is None:
        return None
    try:
        return ordered_range(bounds)
    except (TypeError, ValueError):
        return None


def view_key(tab):
    return "time" if tab == "time" else "frequency"


def change_view(state, cache_id, tab, default_range, bounds=None, y_bounds=None, action="zoom", reset_y=False):
    """Keep shared FFT zoom and a bounded back history; discard obsolete batches."""
    if not state or state.get("cache_id") != cache_id:
        state = {"cache_id": cache_id, "views": {}, "revision": 0}
    updated = copy.deepcopy(state)
    key = view_key(tab)
    view = updated["views"].setdefault(key, {"x": list(default_range), "y": {}, "history": []})
    current = {"x": view["x"], "y": view["y"]}
    if action == "back":
        if not view["history"]:
            return state
        target = view["history"].pop()
    else:
        target = copy.deepcopy(current)
        if action == "reset":
            target = {"x": list(default_range), "y": {}}
        else:
            if reset_y or action == "fit_y":
                target["y"].pop(tab, None)
            if bounds is not None:
                target["x"] = ordered_range(bounds)
            if y_bounds is not None:
                target["y"][tab] = ordered_range(y_bounds)
        same_y = current["y"].keys() == target["y"].keys() and all(
            np.allclose(current["y"][name], target["y"][name], rtol=1e-10, atol=1e-12)
            for name in current["y"]
        )
        if np.allclose(current["x"], target["x"], rtol=1e-10, atol=1e-12) and same_y:
            return state
        view["history"] = (view["history"] + [current])[-30:]
    view.update(target)
    updated["revision"] += 1
    return updated


def _finite_spectrum(frequency, signal):
    frequency, signal = np.asarray(frequency, dtype=float), np.asarray(signal, dtype=float)
    finite = np.isfinite(frequency) & np.isfinite(signal)
    if not finite.all():
        frequency, signal = frequency[finite], signal[finite]
    # FFT axes already ascend. Keep sorting for imported, unordered spectra.
    if len(frequency) >= 2 and np.all(frequency[1:] > frequency[:-1]):
        return frequency, signal
    order = np.argsort(frequency)
    frequency, signal = frequency[order], signal[order]
    if len(frequency) < 2 or np.any(frequency[1:] <= frequency[:-1]):
        raise ValueError("The spectrum needs at least two distinct finite frequencies.")
    return frequency, signal


def region_samples(frequency, signal, bounds, interpolate_edges=False):
    """Select actual samples, optionally interpolating exact integration endpoints."""
    lower, upper = ordered_range(bounds)
    if lower < frequency[0] or upper > frequency[-1]:
        raise ValueError("The region extends outside the acquired frequency range.")
    if not interpolate_edges:
        start = np.searchsorted(frequency, lower)
        stop = np.searchsorted(frequency, upper, side="right")
        return frequency[start:stop], signal[start:stop]
    start = np.searchsorted(frequency, lower, side="right")
    stop = np.searchsorted(frequency, upper)
    # Include the two bracketing bins for exact interpolation at both ends.
    span = slice(start - 1, stop + 1)
    left, right = np.interp([lower, upper], frequency[span], signal[span])
    x = np.concatenate(([lower], frequency[start:stop], [upper]))
    y = np.concatenate(([left], signal[start:stop], [right]))
    return x, y


def measure_spectrum(processed, phase, regions, integral_method="signed", baseline="none", representation="fft_real"):
    """Measure real or magnitude FFT using peak / sample noise SD.

    Measurements never use display offsets, display scale, or reduced plot data.
    Integration is trapezoidal with interpolated bounds. Noise SD uses ddof=1
    and needs at least eight actual bins. These are descriptive measurements,
    not uncertainty estimates; zero filling does not create independent data.
    """
    if representation == "fft_amp":
        signal = np.abs(processed["fft_fid"])
    elif representation == "fft_real":
        signal = np.real(processed["fft_fid"] * np.exp(1j * np.deg2rad(float(phase))))
    else:
        raise ValueError("Choose FFT real or FFT amplitude for region analysis.")
    frequency, signal = _finite_spectrum(processed["f_axis"], signal)
    result = {"integral": None, "curve": None, "peak": None, "noise_sd": None, "snr": None, "notes": []}
    noise = None
    if regions.get("noise"):
        try:
            _, noise = region_samples(frequency, signal, regions["noise"])
            if len(noise) < 8:
                raise ValueError("Choose a noise region containing at least eight frequency bins.")
            result["noise_sd"] = float(np.std(noise, ddof=1))
        except ValueError as error:
            noise = None
            result["notes"].append(str(error))

    if regions.get("integral"):
        try:
            x, y = region_samples(frequency, signal, regions["integral"], interpolate_edges=True)
            if baseline == "endpoints":
                y = y - np.interp(x, [x[0], x[-1]], [y[0], y[-1]])
            elif baseline == "noise":
                if noise is None:
                    raise ValueError("Select a valid noise region to use its mean as the integral baseline.")
                y = y - np.mean(noise)
            if integral_method == "absolute":
                y = np.abs(y)
            areas = np.diff(x) * (y[:-1] + y[1:]) / 2
            cumulative = np.concatenate(([0.0], np.cumsum(areas)))
            result["integral"] = float(cumulative[-1])
            result["curve"] = (x, cumulative)
        except ValueError as error:
            result["notes"].append(str(error))

    if regions.get("signal") and noise is not None:
        try:
            signal_bounds, noise_bounds = ordered_range(regions["signal"]), ordered_range(regions["noise"])
            if max(signal_bounds[0], noise_bounds[0]) < min(signal_bounds[1], noise_bounds[1]):
                raise ValueError("Signal and noise regions must not overlap.")
            _, peaks = region_samples(frequency, signal, signal_bounds)
            if not len(peaks):
                raise ValueError("The signal region contains no frequency bins.")
            result["peak"] = float(np.max(np.abs(peaks - np.mean(noise))))
            if result["noise_sd"] <= 0:
                raise ValueError("Noise standard deviation is zero; SNR is undefined.")
            result["snr"] = result["peak"] / result["noise_sd"]
        except ValueError as error:
            result["notes"].append(str(error))
    return result
