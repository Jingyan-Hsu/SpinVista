"""Private child process. One JSON request per line, binary little-endian arrays on load."""
import json
from pathlib import Path
import sys

import h5py
import numpy as np

import kernel
import key_formula
import processing
import peaks
import trends
from spectrum_analysis import measure_spectrum

cache = []


def shared_keys(files):
    common = None
    for path in files:
        with h5py.File(path, "r") as f:
            if "sampling_rate" not in f.attrs or not 0 < float(f.attrs["sampling_rate"]) < np.inf:
                raise ValueError(f"{Path(path).name} has no valid sampling_rate.")
            keys = {k for k in f if k != "exp_config" and isinstance(f[k], h5py.Dataset)
                    and f[k].ndim == 1 and f[k].dtype.kind in "iuf" and f[k].size > 1}
            common = keys if common is None else common & keys
    if not common:
        raise ValueError("No shared one-dimensional signal. Check file formats and dataset keys.")
    return sorted(common)


def reduced(x, y, limit=2000):
    idx = np.unique(np.linspace(0, len(x)-1, min(len(x), limit), dtype=int))
    return np.column_stack((x[idx], y[idx])).tolist()


def catalog_row(path, key, item, band):
    fft = item["fft_fid"][item["f_axis"] <= band[1]]
    if not len(fft) or not np.isfinite(fft).all():
        raise ValueError(f"Check signal {path} / {key}")
    peak = np.max(np.abs(fft[1:]), initial=0.) or 1.
    # Match array_split exactly. Its first remainder bins have one extra sample.
    count = min(160, len(fft))
    width, remainder = divmod(len(fft), count)
    split = (width + 1) * remainder
    thumb = []
    for block, size in ((fft[:split], width + 1), (fft[split:], width)):
        bins = block.reshape(-1, size)
        strongest = bins[np.arange(len(bins)), np.abs(bins).argmax(axis=1)]
        thumb.extend([[v.real, v.imag] for v in strongest / peak])
    return dict(path=path, key=key, thumbnail=thumb)


def catalog_signals(req):
    preview = req["op"] == "virtual"
    result = dict(catalog=[], skipped=[])
    if preview:
        key_formula.coefficients(req["formula"])
        definitions = {"": req["formula"]}
    else:
        definitions = req.get("virtual_keys", {})
    for path in req["files"]:
        settings = dict(req, files=[path])
        if not preview:
            raw = shared_keys([path])
            for key in raw:
                item, _ = next(processing.prepare(settings, [key]))
                result["catalog"].append(catalog_row(path, key, item, req["band"]))
        for key, expression in definitions.items():
            try:
                if not preview and key in raw:
                    raise ValueError(f"{Path(path).name} already contains key {key}.")
                settings["math"] = dict(kind="Virtual", formula=expression)
                item, label = next(processing.prepare(settings, [key]))
                row = catalog_row(path, key, item, req["band"])
                if preview and "preview" not in result:
                    result["preview"] = processing.preview_curves(item, label, dict(
                        req, tab="fft_real", phase=0., delay=0., pivot=0.))
                result["catalog"].append(dict(row, formula=expression))
            except (OSError, ValueError, TypeError, KeyError, RuntimeError) as error:
                result["skipped"].append(f"{key} · {error}" if key else str(error))
    return result


def process(req):
    global cache
    if req["op"] == "self-test":
        from tempfile import TemporaryDirectory
        with TemporaryDirectory() as folder:
            path = Path(folder) / "sample.h5"
            with h5py.File(path, "w") as f:
                f.attrs["sampling_rate"] = 100
                f["X"] = np.cos(2 * np.pi * 2 * np.arange(1000) / 100)
            return process(dict(req, op="load", files=[str(path)]))
    if req["op"] == "trend":
        return dict(trend=trends.trend(req)), []
    if req["op"] in ("catalog", "virtual"):
        return dict(inspect=catalog_signals(req)), []
    if req["op"] in ("load","inspect"):
        if req.get("records"):
            records = req["records"]
            keys = [r["key"] for r in records]
            common = sorted(set(keys))
            def signals():
                for r in records:
                    if r["params"]["rescale_data"] and not r["params"]["cal_factor"]:
                        raise ValueError("Calibration factor cannot be zero.")
                    item, label = next(processing.prepare(r, [r["key"]]))
                    if r.get("math", {}).get("kind") == "Virtual":
                        label = f'{Path(r["files"][0]).name} / {r["key"]} · {r["math"]["formula"]}'
                    factor = r.get("factor",1.)
                    shift = r.get("shift",0.)
                    if factor != 1. or shift:
                        # Use the same frequency bins as the viewer with a
                        # shifted origin. Do not resample or wrap the spectrum.
                        item = dict(item, fft_fid=item["fft_fid"]*factor,
                                    fid=item["fid"]*factor, f_axis=item["f_axis"]+shift)
                    yield item, label
            prepared=signals()
        else:
            files = req["files"]
            formula = req.get("math", {}).get("kind") in ("Formula", "Virtual")
            if formula:
                keys = common = [req["math"]["formula"]]
            else:
                common = shared_keys(files)
                keys = [k for k in req["keys"] if k in common] or common[:1]
            params = req["params"]
            if params["rescale_data"] and params["cal_factor"] == 0:
                raise ValueError("Calibration factor cannot be zero.")
            prepared = processing.prepare(req, keys, req["op"] == "inspect" and not formula)
        if req["op"] == "inspect":
            preview = processing.preview_curves(*next(prepared), req)
            # Show only the focused file, but check the full batch before enabling Create.
            if not req.get("records") and formula:
                for item, label in prepared:
                    if not np.isfinite(item["fft_fid"]).all():
                        raise ValueError(f"Check signal values in {label}.")
                    mask = (item["f_axis"] >= req["band"][0]) & (item["f_axis"] <= req["band"][1])
                    if mask.sum() < 2:
                        raise ValueError(f"Check the frequency range for {label}.")
                preview["validated"] = len(files)
            return dict(inspect=preview), []
        items = []
        traces, arrays = [], []
        for item, label in prepared:
            fid, fft, freq = item["fid"], item["fft_fid"], item["f_axis"]
            # After display transfer all analysis runs on the full-resolution spectrum.
            items.append(dict(f_axis=freq, fft_fid=fft))
            if len(fid) < 2 or not np.isfinite(fft).all():
                raise ValueError(f"Check signal length and finite values in {label}.")
            stride = max(1, int(np.ceil(item["sampling_rate"] / 500.0)))
            traces.append(dict(label=label, dt=stride / item["sampling_rate"], df=float(freq[1]-freq[0]), origin=float(freq[0]),
                               nt=len(fid[::stride]), nf=len(freq)))
            arrays.extend((np.ascontiguousarray(fid[::stride]), fft.real, fft.imag))
        cache = items
        return dict(traces=traces, common=common, keys=keys), arrays
    if req["op"] not in ("measure", "fit", "preview", "track", "global") or not cache:
        raise ValueError("Open data first.")
    rows = []
    profiles = req.get("profiles") or [{} for _ in cache]
    if len(profiles) != len(cache):
        raise ValueError("Spectrum list changed. Reload the page.")
    items = []
    for i, raw in enumerate(cache):
        if req.get("scope") not in (None, i) or (req.get("subset") and i not in req["subset"]):
            continue
        r = dict(req, **profiles[i])
        item = processing.rotate(raw, r.get("delay",0.), r.get("pivot",0.))
        if req["op"] == "global":
            item = dict(item, fft_fid=item["fft_fid"] * np.exp(1j*np.deg2rad(r["phase"])))
        items.append((i,item))
    if req["op"] == "track":
        return dict(rows=peaks.track(items, req)), []
    if req["op"] == "global":
        return dict(rows=peaks.global_fit(items, dict(req, phase=0.))), []
    for i, item in items:
        r = dict(req, **profiles[i])
        row = dict(index=i)
        try:
            if req["op"] == "measure":
                result = measure_spectrum(item, r["phase"], r["regions"], r["method"],
                                          r["baseline"], r["tab"])
                curve = result.pop("curve")
                if curve is not None:
                    row["curve"] = reduced(*curve)
                row.update(result)
                if r.get("intervals"):
                    row["areas"] = [measure_spectrum(item, r["phase"], dict(r["regions"], integral=bounds),
                                      r["method"],r["baseline"],r["tab"])["integral"] for bounds in r["intervals"]]
            else:
                lo, hi = r["regions"]["fit"]
                pos = [p["f0"] for p in r["guesses"]]
                if not pos or not all(lo <= f <= hi for f in pos):
                    raise ValueError("Put the peak centers inside the fit interval.")
                mask = (item["f_axis"] >= lo) & (item["f_axis"] <= hi)
                f = item["f_axis"][mask]
                y = (item["fft_fid"][mask] * np.exp(1j * np.deg2rad(r["phase"]))).real
                if r["op"] == "fit":
                    components, rms = kernel.fit_multi_lorentzian(f, y, pos, r["guesses"])
                else:
                    components = kernel.preview_lorentzian_components(f, y, pos, r["guesses"])
                    rms = None
                row = peaks.fit_row(i, f, y, components, rms)
        except (ValueError, RuntimeError, TypeError, KeyError) as exc:
            row["notes"] = [str(exc)]
        rows.append(row)
    return dict(rows=rows), []


def respond(line, out):
    try:
        response, arrays = process(json.loads(line))
        header = json.dumps(response, allow_nan=False)
    except Exception as exc:
        header, arrays = json.dumps({"error": str(exc)}), []
    out.write(header.encode("ascii") + b"\n")
    for a in arrays:
        out.write(np.ascontiguousarray(a, dtype="<f8"))
    out.flush()


def main():
    for line in sys.stdin.buffer:
        respond(line, sys.stdout.buffer)


if __name__ == "__main__":
    main()
