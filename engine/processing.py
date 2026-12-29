"""Optional operations. Keep original signal preparation and FFT scaling intact."""
from pathlib import Path
import numpy as np
import h5py
import kernel
import key_formula


def window(fid, sr, settings):
    name = settings.get("window", "Off")
    if name == "Off":
        return fid
    t = np.arange(len(fid)) / sr
    width = settings.get("lb", 10.) / 1000.
    if width < 0:
        raise ValueError("Line broadening must be nonnegative.")
    if name == "Exponential":
        return fid * np.exp(-np.pi * width * t)
    if name == "Gaussian":
        return fid * np.exp(-(np.pi * width * t)**2 / (4*np.log(2)))
    if name == "Hann":
        # A decaying half-Hann preserves the first FID sample.
        return fid * (.5 + .5*np.cos(np.pi*t/t[-1]))
    raise ValueError("Unknown window function.")


def correct_baseline(f, fft, settings, band):
    degree = {"Off": -1, "Constant": 0, "Linear": 1, "Quadratic": 2}[settings.get("background", "Off")]
    if degree < 0:
        return fft
    lo, hi = band
    inside = (f >= lo) & (f <= hi)
    x = (f[inside]-lo)*2/(hi-lo)-1
    data = fft[inside]
    keep = np.ones(x.size, dtype=bool)
    if settings.get("exclude"):
        left, right = settings["protected"]
        if left >= right:
            raise ValueError("Check the peak exclusion range.")
        keep &= (f[inside] < left) | (f[inside] > right)
    for _ in range(6):
        if keep.sum() < max(8, degree+2):
            raise ValueError("Too few baseline bins. Widen the band or reduce the exclusion.")
        poly = np.polynomial.polynomial
        fit = poly.polyval(x, poly.polyfit(x[keep], data[keep], degree))
        err = abs(data-fit)
        threshold = max(np.median(err[keep])*3.5, 1e-12*max(1., abs(data).max()))
        reduced = keep & (err <= threshold)
        if np.array_equal(reduced, keep):
            break
        keep = reduced
    output = fft.copy()
    output[inside] -= fit
    return output


def rotate(item, delay, pivot):
    if not delay:
        return item
    factor = np.exp(2j*np.pi*(item["f_axis"]-pivot)*delay/1000.)
    return dict(item, fft_fid=item["fft_fid"]*factor)


def read(path, key):
    with h5py.File(path, "r") as f:
        if key not in f:
            raise ValueError(f"{Path(path).name} has no channel {key}.")
        return float(f.attrs["sampling_rate"]), np.asarray(f[key][:])


def combine(req, keys):
    op = req.get("math", {})
    kind = op.get("kind", "Original")
    files = req["files"]

    def matched(path, key, sr, n):
        rate, y = read(path, key)
        if rate != sr or len(y) != n:
            raise ValueError("Arithmetic needs matching sampling rates and sample counts.")
        return y

    if kind in ("Formula", "Virtual"):
        yield from key_formula.signals(files, op["formula"])
        return
    if kind == "Average":
        for key in keys:
            sr, y = read(files[0], key)
            y = y.astype(float, copy=False)
            for path in files[1:]:
                y += matched(path, key, sr, len(y))
            yield sr, y/len(files), f"Mean of {len(files)} / {key}"
        return
    for path in files:
        if kind in ("Projection", "Channels"):
            a, b = op["a"], op["b"]
            sr, y = read(path, a)
            z = matched(path, b, sr, len(y))
            if kind == "Projection":
                angle = np.deg2rad(op["angle"])
                y = np.cos(angle)*y + np.sin(angle)*z
                label = f"{a}/{b} at {op['angle']:g}°"
            else:
                y = y.astype(float, copy=False) + op["gain"]*z
                label = f"{a} {op['gain']:+g} × {b}"
            yield sr, y, f"{Path(path).name} / {label}"
            continue
        for key in keys:
            sr, y = read(path, key)
            label = f"{Path(path).name} / {key}"
            if kind == "Reference":
                ref = op.get("reference")
                if not ref:
                    raise ValueError("Choose a reference file.")
                y = y.astype(float, copy=False) + op["gain"]*matched(ref, key, sr, len(y))
                label += f" {op['gain']:+g} × {Path(ref).name}"
            elif kind != "Original":
                raise ValueError("Unknown arithmetic operation.")
            yield sr, y, label


def prepare(req, keys, preview=False):
    settings = req.get("extra", {})
    band = req.get("band", [0., 5.])
    params = dict(req["params"], p0=0.)
    if not (1 <= params["ZF"] <= 256 and 0 <= params["window_size"] <= 1_000_000
            and 0 <= band[0] < band[1] and params["ini_cut"] >= 0 and params["ave_time"] >= 0):
        raise ValueError("Check the processing limits.")
    for sr, raw, label in combine(req, keys):
        n = len(raw)-int(params["ini_cut"]*sr)
        m = int(round(params["window_size"]*sr)/1000)
        if n < max(2, m+1) or sr <= 0 or not np.isfinite(raw).all():
            raise ValueError(f"Check initial cut, moving average and input data for {label}.")
        fid = kernel.prepare_fid(raw, sr, params)
        item = kernel.transform(window(fid, sr, settings), sr, params)
        item["fft_fid"] = correct_baseline(item["f_axis"], item["fft_fid"], settings, band)
        yield item, label
        if preview:
            break


def preview_curves(item, label, req):
    def envelope(x, y):
        if len(y) <= 800:
            return np.column_stack((x, y)).tolist()
        idx = []
        for group in np.array_split(np.arange(len(y)), 400):
            idx.extend(sorted([group[y[group].argmin()], group[y[group].argmax()]]))
        return np.column_stack((x[idx], y[idx])).tolist()

    x = item["f_axis"]
    lo, hi = req["band"]
    mask = (x >= lo) & (x <= hi)
    if mask.sum() < 2:
        raise ValueError("No FFT interval in the chosen range.")
    y = rotate(item, req["delay"], req["pivot"])["fft_fid"]
    y = abs(y) if req.get("tab") == "fft_amp" else (y*np.exp(1j*np.deg2rad(req["phase"]))).real
    return dict(label=label, time=envelope(item["t"], item["fid"]), fft=envelope(x[mask], y[mask]))

