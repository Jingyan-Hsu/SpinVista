"""End-to-end key arithmetic, including preview and project reload requests."""
from pathlib import Path
import tempfile
import unittest

import h5py
import numpy as np

import kernel
import key_formula
from test_worker import PARAMS
import worker


class KeyFormulaTests(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.paths = [str(Path(tmp.name) / f"scan{i}.h5") for i in [1, 2]]
        for i, path in enumerate(self.paths):
            with h5py.File(path, "w") as f:
                f.attrs["sampling_rate"] = 100
                f["X"] = np.arange(600, dtype=np.int16) + 30000
                f["Y"] = np.full(600, 20000, dtype=np.int16)
                f["aux 1"] = np.arange(600, dtype=float)
                if i == 0:
                    f["Z"] = np.ones(600)
                f["short"] = np.ones(30)
        self.req = dict(op="inspect", files=self.paths, keys=["X"], params=PARAMS,
                        phase=0, delay=0, pivot=0, tab="fft_real", band=[0,5])

    def test_combinations(self):
        for text, weights in [
                ("X+Y", {"X":1, "Y":1}), ("X-Y", {"X":1, "Y":-1}),
                ("X+2Y", {"X":1, "Y":2}), ("X+2*Y", {"X":1, "Y":2}),
                ("2(X - 0.25Y)/4", {"X":.5,"Y":-.125}),
                ('1e-2 * "aux 1" + (X + Y)/2 - X', {"aux 1":.01,"X":-.5,"Y":.5}),
                ("Y * (1+2)", {"Y":3}), ("-X+Y", {"X":-1,"Y":1})]:
            with self.subTest(text=text):
                self.assertEqual(key_formula.coefficients(text), weights)
        for _,raw,_ in key_formula.signals(self.paths,"X+2Y"):
            np.testing.assert_array_equal(raw,70000+np.arange(600))
        with h5py.File(self.paths[0]) as f:
            self.assertEqual(f["X"][0],30000)

    def test_reject_invalid(self):
        for text in ["X/0","X*Y","1+X","(X-Y", "Y.foo", "x[0]", "X**2",
                     "X/Y","abs(X)","1e999X","__import__('os')", "1", "", "a"*513]:
            with self.subTest(text=text), self.assertRaises(ValueError):
                key_formula.coefficients(text)
        for text in ["X+Z","Y+short","x-Y"]:
            with self.subTest(text=text), self.assertRaisesRegex(ValueError, "scan[12].h5"):
                worker.process(dict(self.req,math=dict(kind="Formula",formula=text)))

    def test_preview_and_saved_result(self):
        math = dict(kind="Formula",formula="X+2Y")
        preview=worker.process(dict(self.req,math=math))[0]["inspect"]
        self.assertEqual(preview["validated"],2)
        rec=dict(files=self.paths[:1],params=PARAMS,key="X+2Y",math=math,band=[0,5])
        header, arrays=worker.process(dict(op="load",records=[rec]))
        self.assertIn("X+2Y",header["traces"][0]["label"])
        expected=kernel.process_signal(70000.+np.arange(600),100,PARAMS)
        np.testing.assert_allclose(arrays[0],expected["fid"])
        np.testing.assert_allclose(arrays[1]+1j*arrays[2],expected["fft_fid"])

    def test_virtual_catalog(self):
        # Only the first file has Z. A virtual key must never shadow the raw X.
        req = dict(self.req, op="virtual", formula="X - Z")
        result = worker.process(req)[0]["inspect"]
        self.assertEqual(len(result["catalog"]), 1)
        self.assertIn("scan1", result["preview"]["label"])
        self.assertIn("scan2", result["skipped"][0])
        with self.assertRaises(ValueError):
            worker.process(dict(req, formula="X +"))
        result = worker.process(dict(self.req, op="catalog",
            virtual_keys={"Difference": "X - Z", "X": "Y", "Sum": "X + 2Y"}))[0]["inspect"]
        rows = result["catalog"]
        self.assertEqual(len([r for r in rows if r["key"] == "Difference"]), 1)
        self.assertEqual(len([r for r in rows if r["key"] == "Sum"]), 2)
        self.assertFalse(any("formula" in r for r in rows if r["key"] == "X"))
        self.assertEqual(len(result["skipped"]), 3)
        record = dict(key="Sum", math=dict(kind="Virtual", formula="X + 2Y"),
                      files=self.paths[:1], params=PARAMS, band=[0,5])
        header, arrays = worker.process(dict(op="load", records=[record]))
        self.assertIn("Sum", header["traces"][0]["label"])
        np.testing.assert_allclose(arrays[0], kernel.process_signal(
            70000.+np.arange(600),100,PARAMS)["fid"])
        with h5py.File(self.paths[0]) as f:
            self.assertNotIn("Sum", f)

    def test_real_acquisitions(self):
        files=sorted((Path(__file__).resolve().parents[2]/"Data_viewer/data").glob("*.h5"))
        if not files:
            self.skipTest("Local comparison files not installed")
        for path in files:
            with h5py.File(path) as f:
                raw=f["X"][:].astype(float)+2*f["Z"][:].astype(float)
                expected=kernel.process_signal(raw,float(f.attrs["sampling_rate"]),PARAMS)
            _,arrays=worker.process(dict(self.req,op="load",files=[str(path)],
                                         math=dict(kind="Formula",formula="X+2Z")))
            np.testing.assert_allclose(arrays[1]+1j*arrays[2],expected["fft_fid"],rtol=1e-12,atol=1e-12)
