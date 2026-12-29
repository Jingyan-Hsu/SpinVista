"""Run with python -m unittest discover -s engine from native/."""
import tempfile
import unittest
from pathlib import Path
import h5py
import numpy as np
from worker import process
from kernel import process_signal, lorentzian
from spectrum_analysis import measure_spectrum

PARAMS = dict(cal_factor=1., DC_removing=True, savgol_dc_block=False, savgol_window_seconds=.5,
              savgol_edge_seconds=.2, ini_cut=0., ave_time=2., window_size=4, ZF=1, p0=0., rescale_data=True)


class TestWorker(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.paths = sorted((Path(__file__).resolve().parents[2] / "Data_viewer/data").glob("*.h5"))
        if not self.paths:
            for i in [1, 2]:
                path = Path(folder.name) / f"signal_{i}.0V.h5"
                with h5py.File(path, "w") as f:
                    f.attrs["sampling_rate"] = 100
                    x = np.arange(2000) / 100
                    f["X"] = np.cos(2*np.pi*1.9*x)*i + np.sin(x)
                    f["Z"] = np.cos(2*np.pi*2.1*x)*i + np.cos(x)
                self.paths.append(path)

    def test_worker_arrays_and_measurements(self):
        for params in [PARAMS, dict(PARAMS, savgol_dc_block=True, ini_cut=.02, ZF=2)]:
            response, arrays = process(dict(op="load", files=self.paths, keys=["Z","X"], params=params))
            self.assertEqual(len(response["traces"]), 2*len(self.paths))
            regions = dict(integral=[1, 2], signal=[1, 2], noise=[3, 5])
            rows = process(dict(op="measure", tab="fft_real", phase=29, regions=regions,
                                method="signed", baseline="endpoints"))[0]["rows"]
            for i, path in enumerate(self.paths):
                with h5py.File(path, "r") as f:
                    for j, k in enumerate(["Z", "X"]):
                        expected = process_signal(f[k][:], float(f.attrs["sampling_rate"]), params)
                        n = i*2+j
                        np.testing.assert_array_equal(arrays[3*n+1], expected["fft_fid"].real)
                        np.testing.assert_array_equal(arrays[3*n+2], expected["fft_fid"].imag)
                        direct = measure_spectrum(expected, 29, regions, "signed", "endpoints")
                        for metric in ("integral", "peak", "noise_sd", "snr"):
                            self.assertEqual(direct[metric], rows[n][metric])

    def test_fit_and_preview(self):
        import worker
        freq = np.linspace(0,5,1001)
        worker.cache = [dict(f_axis=freq, fft_fid=lorentzian(freq,2.,.2,.1,0.).astype(complex))]
        for op in ["preview", "fit"]:
            r = process(dict(op=op, phase=0, regions={"fit":[1,3]},
                            guesses=[dict(f0=2., FWHM_mHz=100., I_0=.8*np.pi, p0=0.)]))[0]["rows"][0]
            self.assertAlmostEqual(r["components"][0]["f0"],2.)
            self.assertGreater(len(r["curve"]),10)

    def test_invalid_key_and_file(self):
        with self.assertRaises((ValueError, OSError)):
            process(dict(op="load", files=["missing.h5"], keys=[], params=PARAMS))

    def test_roundtrip(self):
        response, arrays = process(dict(op="self-test", keys=[], params=PARAMS))
        self.assertEqual(len(arrays),3)
        self.assertEqual(response["keys"],["X"])
