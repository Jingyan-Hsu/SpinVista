"""Verify independent processing against the reference signal routines."""
import tempfile
import unittest
from pathlib import Path
import h5py
import numpy as np
from kernel import process_signal
from spectrum_analysis import measure_spectrum
from test_worker import PARAMS
from worker import process


class IndependentSignals(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.files = [str(Path(temp.name)/f"{n}.h5") for n in range(2)]
        t = np.arange(2001) / 100.
        self.raw = [np.cos(2*np.pi*t), 3*np.sin(2*np.pi*t)]
        for i, file in enumerate(self.files):
            with h5py.File(file, "w") as f:
                f.attrs["sampling_rate"] = 100
                f[["Z","X"][i]] = self.raw[i]
                f["exp_config"] = np.arange(20)
        self.records = [dict(files=[file], key=k, params=dict(PARAMS, ZF=i+1), band=[0.,5.])
                        for i, (file,k) in enumerate(zip(self.files, ["Z","X"]))]

    def test_missing_keys_never_substitute_channels(self):
        reply, _ = process(dict(op="catalog", files=self.files, params=PARAMS, band=[0.,5.]))
        self.assertEqual([r["key"] for r in reply["inspect"]["catalog"]], ["Z","X"])
        self.records[0]["key"] = "X"
        with self.assertRaisesRegex(ValueError, "no channel X"):
            process(dict(op="load", records=self.records))

    def test_independent_phase_zero_fill_regions_and_scope(self):
        _, arrays = process(dict(op="load", records=self.records))
        profiles = [dict(phase=angle, regions=dict(integral=[.75,1.25]), intervals=[[.9,1.1]],
                         method="signed",baseline="none") for angle in [0.,90.]]
        req = dict(op="measure", tab="fft_real", profiles=profiles)
        rows = process(req)[0]["rows"]
        for i, p in enumerate(profiles):
            expected = process_signal(self.raw[i],100,self.records[i]["params"])
            np.testing.assert_array_equal(arrays[3*i+1],expected["fft_fid"].real)
            for bounds, measured in [(p["regions"]["integral"],rows[i]["integral"]),
                                     (p["intervals"][0],rows[i]["areas"][0])]:
                original = measure_spectrum(expected,p["phase"],dict(integral=bounds))
                self.assertAlmostEqual(original["integral"],measured)
        subset = process(dict(req, subset=[1]))[0]["rows"]
        self.assertEqual([r["index"] for r in subset],[1])

    def test_shift_gain_are_absolute_and_do_not_touch_acquisition(self):
        self.records[0].update(shift=.12, factor=3.)
        reply, data = process(dict(op="load", records=self.records))
        self.assertAlmostEqual(reply["traces"][0]["origin"], .12)
        self.assertEqual(reply["traces"][1]["origin"], 0.)
        expected = process_signal(self.raw[0],100,PARAMS)
        np.testing.assert_allclose(data[1],3*expected["fft_fid"].real)
        with h5py.File(self.files[0],"r") as f:
            np.testing.assert_array_equal(f["Z"][:],self.raw[0])
