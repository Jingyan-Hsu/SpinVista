"""Generate a small, reproducible two-channel sweep and check the packaged worker."""
from pathlib import Path
import argparse
import json
import subprocess
import numpy as np
import h5py


def samples(folder):
    folder.mkdir(parents=True, exist_ok=True)
    t = np.arange(4000) / 200.
    shared = .4 * np.cos(2 * np.pi * 3.5 * t)
    for i in range(1, 5):
        d = i * np.cos(2 * np.pi * 2 * t)
        with h5py.File(folder / f"Demo_{i}.0V.h5", "x") as f:
            f.attrs["sampling_rate"] = 200.
            f["X"] = shared + d
            f["Y"] = shared - d


def check(worker, folder):
    files = [str(p.resolve()) for p in sorted(folder.glob("Demo_*.h5"))]
    if len(files) != 4:
        raise ValueError("Expected the four supplied Demo HDF5 files")
    params = dict(cal_factor=1., DC_removing=True, savgol_dc_block=False,
                  savgol_window_seconds=.5, savgol_edge_seconds=.2,
                  ini_cut=0., ave_time=2., window_size=4, ZF=1, p0=0., rescale_data=False)
    base = dict(files=files, params=params, keys=["X"], band=[0., 5.])
    records = [dict(files=[p], params=params, key="Difference", band=[0., 5.],
                    math=dict(kind="Virtual", formula="X - Y")) for p in files]
    requests = [
        dict(base, op="catalog", virtual_keys={"Difference": "X - Y"}),
        dict(op="load", records=records),
        dict(op="measure", tab="fft_real", phase=0., regions={"integral": [1.8, 2.2]},
             method="signed", baseline="none"),
        dict(op="track", channels=1, regions={"track": [1.6, 2.4]},
             tracking=dict(count=1, threshold=10., spacing=20., jump=80.)),
        dict(op="trend", model="Linear", points=[[i, 2*i] for i in range(4)]),
    ]
    payload = "".join(json.dumps(r) + "\n" for r in requests).encode()
    output = subprocess.run([worker], input=payload, stdout=subprocess.PIPE,
                            check=True, timeout=120).stdout
    import io
    stream = io.BytesIO(output)

    def reply():
        header = json.loads(stream.readline())
        if "error" in header:
            raise RuntimeError(header["error"])
        return header

    catalog = reply()["inspect"]["catalog"]
    assert len(catalog) == 12
    assert {r["key"] for r in catalog} == {"X", "Y", "Difference"}
    traces = reply()["traces"]
    assert len(traces) == 4
    for i, trace in enumerate(traces, 1):
        assert "Difference" in trace["label"]
        count = trace["nt"] + 2 * trace["nf"]
        arrays = np.frombuffer(stream.read(count * 8), dtype="<f8")
        re, im = np.split(arrays[trace["nt"]:], 2)
        spectrum = np.hypot(re, im)
        np.testing.assert_allclose(spectrum.argmax() * trace["df"], 2., atol=1e-8)
        np.testing.assert_allclose(spectrum.max(), 20. * i, rtol=1e-9)
        assert spectrum[round(3.5 / trace["df"])] < 1e-8
    areas = [r["integral"] for r in reply()["rows"]]
    np.testing.assert_allclose(areas, [1., 2., 3., 4.], atol=1e-8)
    peaks = [r["components"][0]["f0"] for r in reply()["rows"]]
    np.testing.assert_allclose(peaks, 2., atol=.001)
    assert reply()["trend"]["rms"] < 1e-8
    assert not stream.read()
    print("PASS  Four files, X and Y, Difference, FFT, integration, peak tracking and linear fit")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("samples", type=Path)
    parser.add_argument("--make", action="store_true")
    parser.add_argument("--worker", type=Path)
    args = parser.parse_args()
    if args.make:
        samples(args.samples)
    if args.worker:
        check(args.worker.resolve(), args.samples)
    if not args.make and not args.worker:
        parser.error("Use --make or --worker PATH")
