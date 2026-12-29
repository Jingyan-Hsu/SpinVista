from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import numpy as np
import h5py
import kernel, processing, peaks, trends, worker
from test_worker import PARAMS


class Extensions(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.files = []
        for i in [1,2,3]:
            p = Path(tmp.name)/f"scan{i}.h5"
            with h5py.File(p, "w") as f:
                f.attrs["sampling_rate"] = 100
                t = np.arange(1000)/100.
                f["X"] = i*np.cos(2*np.pi*2*t)
                f["Z"] = i*np.sin(2*np.pi*3*t)
            self.files.append(str(p))
        self.req = dict(op="load",files=self.files,params=PARAMS,keys=["X"],band=[0,5])

    def test_arithmetic_validation_and_average(self):
        _, arrays = worker.process(self.req)
        _, avg = worker.process(dict(self.req,math=dict(kind="Average")))
        np.testing.assert_allclose(avg[0],arrays[3],atol=1e-12)
        _, sub = worker.process(dict(self.req,math=dict(kind="Reference",gain=-1,reference=self.files[0])))
        np.testing.assert_allclose(sub[0],0.,atol=1e-15)
        np.testing.assert_allclose(sub[3],arrays[0],atol=1e-12)
        _, z = worker.process(dict(self.req,keys=["Z"]))
        _, mix = worker.process(dict(self.req,math=dict(kind="Projection",angle=90,a="X",b="Z")))
        np.testing.assert_allclose(z[0],mix[0],atol=1e-12)
        with h5py.File(self.files[0],"r+") as f:
            f.attrs["sampling_rate"] = 80.
        with self.assertRaises(ValueError):
            worker.process(dict(self.req, math=dict(kind="Average")))

    def test_integer_channels_and_merged_peaks(self):
        for path in self.files:
            with h5py.File(path, "r+") as data:
                data["A"] = np.arange(1000, dtype=np.int16)
                data["B"] = np.arange(1000, dtype=np.int16)*2
        req = dict(self.req, math=dict(kind="Channels", a="A", b="B", gain=-.5))
        for _, signal, _ in processing.combine(req, ["A"]):
            np.testing.assert_array_equal(signal, np.zeros(1000))
        f = np.linspace(0, 2, 401)
        items = [(i, dict(f_axis=f, fft_fid=sum(np.exp(-((f-a)/.01)**2) for a in loc)))
                 for i, loc in enumerate([[.95, 1.05], [1.], [.96, 1.04]])]
        rows = peaks.track(items, dict(channels=1, regions=dict(track=[0,2]),
                           tracking=dict(count=2, threshold=10, spacing=20, jump=80)))
        self.assertEqual(rows[1]["components"], [None, None])
        self.assertAlmostEqual(rows[2]["gap"], 80.)

    def test_thumbnail_keeps_the_same_complex_peaks(self):
        for length in (1, 100, 160, 161, 225, 320, 997):
            fft = np.resize([1j, 1, -3j, 3, 0, 7j, -7], length)
            item = dict(fft_fid=fft, f_axis=np.linspace(0, 5, length))
            thumb = worker.catalog_row("file", "X", item, [0,5])["thumbnail"]
            scale = np.max(abs(fft[1:]), initial=0.) or 1.
            expected = [v[np.argmax(abs(v))]/scale for v in np.array_split(fft, min(160, length))]
            np.testing.assert_array_equal([complex(*p) for p in thumb], expected)

    def test_one_transform_per_windowed_signal(self):
        params = dict(PARAMS, ZF=3, window_size=30, ini_cut=.1)
        with h5py.File(self.files[0]) as f:
            original = kernel.process_signal(f["X"][:], 100., params)
        for mode in ["Off", "Exponential", "Gaussian", "Hann"]:
            settings = dict(window=mode, lb=25.)
            expected = processing.window(original["fid"], 100., settings)
            req = dict(self.req, files=self.files[:1], params=params, extra=settings)
            with patch.object(np.fft, "rfft", wraps=np.fft.rfft) as fft:
                _, arrays = worker.process(req)
                self.assertEqual(fft.call_count, 1, mode)
            np.testing.assert_array_equal(arrays[0], expected)
            np.testing.assert_array_equal(arrays[1]+1j*arrays[2], np.fft.rfft(expected, n=3*len(expected))/100.)

    def test_cache_keeps_only_frequency_data(self):
        worker.process(self.req)
        for item in worker.cache:
            self.assertEqual(set(item), {"f_axis", "fft_fid"})

    def test_sorted_spectrum_fast_path(self):
        from spectrum_analysis import _finite_spectrum, region_samples
        x = np.arange(10, dtype=float)
        y = x**2
        f, values = _finite_spectrum(np.r_[x[::-1], np.nan], np.r_[y[::-1], 0])
        np.testing.assert_array_equal(f, x)
        with self.assertRaises(ValueError):
            _finite_spectrum([0,1,1], [1,2,3])
        for edges in [[0.,9.], [1.,4.], [1.1,1.3], [1.25,4.75]]:
            a, b = edges
            xf, yf = region_samples(f, values, edges, True)
            np.testing.assert_array_equal(xf, np.r_[a, x[(x>a)&(x<b)], b])
            np.testing.assert_array_equal(yf, np.interp(xf, x, y))
            np.testing.assert_array_equal(region_samples(x, y, edges)[0], x[(x>=a)&(x<=b)])

    def test_windows_baseline_and_delay(self):
        x = np.arange(101)/100.
        for mode, expected in [("Gaussian", np.exp(-np.pi**2/(4*np.log(2)))),
                               ("Exponential", np.exp(-np.pi)), ("Hann",0.)]:
            y=processing.window(np.ones_like(x),100,dict(window=mode,lb=1000))
            self.assertAlmostEqual(y[0],1)
            self.assertAlmostEqual(y[-1],expected)
        y = (2+3j)*x**2+x
        y[55] += 5
        out = processing.correct_baseline(x,y,dict(background="Quadratic"),[0,1])
        np.testing.assert_allclose(out, (np.arange(101)==55)*5,atol=1e-10)
        spec = processing.rotate(dict(f_axis=x,fft_fid=np.ones_like(x)),500,.5)
        np.testing.assert_allclose(spec["fft_fid"][[0,50,100]],[-1j,1,1j],atol=1e-12)

    def test_preview_not_committed_and_full_resolution_phase(self):
        worker.process(self.req)
        old = worker.cache
        req = dict(self.req,op="inspect",delay=40,pivot=1,phase=30,extra=dict(window="Exponential",lb=20))
        inspect=worker.process(req)[0]["inspect"]
        self.assertIn("time", inspect)
        self.assertIs(old,worker.cache)
        args=dict(op="measure",phase=30,delay=40,pivot=1,regions=dict(integral=[1.5,2.5]),method="signed",
                  baseline="none",tab="fft_real")
        rows=worker.process(args)[0]["rows"]
        item=old[0]
        y=(item["fft_fid"]*np.exp(1j*(np.pi/6+.08*np.pi*(item["f_axis"]-1)))).real
        sl=slice(15,26)
        self.assertAlmostEqual(rows[0]["integral"],np.trapezoid(y[sl],item["f_axis"][sl]))

    def test_track_changes_in_height_and_missing_peak(self):
        x=np.linspace(0,3,601)
        items=[]
        for i in range(5):
            y=(i+1)*np.exp(-((x-1-i*.02)/.03)**2)
            if i!=2:
                y+=(5-i)*np.exp(-((x-2+i*.02)/.03)**2)
            items.append((i,dict(f_axis=x,fft_fid=y)))
        rows=peaks.track(items,dict(channels=1,regions=dict(track=[0,3]),
                         tracking=dict(count=2,threshold=10,spacing=30,jump=70)))
        self.assertIsNone(rows[2]["components"][1])
        self.assertTrue(rows[2]["notes"])
        self.assertAlmostEqual(rows[-1]["components"][0]["f0"],1.08)
        self.assertAlmostEqual(rows[-1]["gap"],840)

    def test_global_linear_centers_and_shared_width(self):
        f=np.linspace(1.,3.,151)
        items=[(k,dict(f_axis=f,fft_fid=kernel.lorentzian(f,1.9+k*.025,1.+k,.15,18))) for k in range(4)]
        req={"global":dict(centers="Linear",width=True,phase=True,radius=300),
             "regions":dict(fit=[1,3]),"x":list(range(4)),"phase":0,"guesses":[dict(f0=1.94)]}
        rows=peaks.global_fit(items,req)
        for k,r in enumerate(rows):
            c=r["components"][0]
            self.assertAlmostEqual(c["f0"],1.9+.025*k,places=5)
            self.assertAlmostEqual(c["FWHM_mHz"],150.,places=4)
            self.assertLess(r["rms"],1e-7)
            self.assertIn("se_width",c)

    def test_global_center_constraints(self):
        f = np.linspace(1., 3., 101)
        for mode, centers in [("Free", [1.95,2.01,2.04]), ("Shared", [2.01]*3), ("Locked", [2.]*3)]:
            items = [(k, dict(f_axis=f, fft_fid=kernel.lorentzian(f,c,k+1.,.11,9.)))
                     for k, c in enumerate(centers)]
            opts = dict(centers=mode, width=True, phase=True, radius=100)
            req = {"global":opts, "phase":0., "x":[0.,1.,2.], "guesses":[dict(f0=2.)],
                   "regions":dict(fit=[1.,3.])}
            for row, expected in zip(peaks.global_fit(items, req), centers):
                component = row["components"][0]
                self.assertAlmostEqual(component["f0"], expected, places=6)
                self.assertAlmostEqual(component["FWHM_mHz"], 110., places=4)
                self.assertAlmostEqual(component["p0"], 9., places=4)
                self.assertLess(row["rms"], 1e-6)

    def test_models(self):
        t=np.linspace(0,2,41)
        for key,y in [("Linear",1+3*t),("Polynomial",2*t*t+1),("Decay",.2+np.exp(-t)),
                      ("Buildup",1-np.exp(-t)),("Rabi",np.sin(np.pi*t)**2),
                      ("Damped sine",np.exp(-t)*np.sin(2*np.pi*t)),
                      ("Custom",.3+np.exp(-t))]:
            r=trends.trend(dict(model=key,points=np.column_stack((t,y)),degree=2,
                         expression="a+exp(-b*x)",initial=[1.,1.]))
            self.assertLess(r["rms"],1e-5,key)
        with self.assertRaises(ValueError):
            trends.formula("x.__class__")

    def test_voltage_sweep_when_available(self):
        files=sorted((Path(__file__).resolve().parents[2]/"Data_viewer/data").glob("222336*.h5"))
        if len(files)!=8:
            self.skipTest("Optional lab data absent")
        worker.process(dict(self.req,files=files))
        rows=worker.process(dict(op="track",channels=1,regions=dict(track=[1.45,1.95]),
            tracking=dict(count=2,spacing=40,threshold=20,jump=80)))[0]["rows"]
        self.assertNotIn("gap",rows[0])
        self.assertAlmostEqual(rows[1]["gap"],89,delta=2)
        self.assertAlmostEqual(rows[-1]["gap"],311,delta=2)
        self.assertGreater(rows[2]["ratio"],1.)
        self.assertLess(rows[3]["ratio"],1.)

