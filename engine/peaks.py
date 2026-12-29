"""Peak candidates, continuity tracking and shared-parameter fits."""
import numpy as np
import kernel


def pairs(x, y, limit=2000):
    idx = np.unique(np.linspace(0, len(x)-1, min(len(x), limit), dtype=int))
    return np.column_stack((x[idx], y[idx])).tolist()


def peak_stats(row):
    peaks = row.get("components", [])
    if len(peaks) >= 2 and peaks[0] and peaks[1]:
        a, b = peaks[:2]
        row["gap"] = 1000*abs(b["f0"]-a["f0"])
        row["center"] = (a["f0"]+b["f0"])/2
        if a["height"]:
            row["ratio"] = b["height"]/a["height"]
    return row


def candidates(item, interval, opts):
    from scipy.signal import find_peaks

    f = item["f_axis"]
    use = (f >= interval[0]) & (f <= interval[1])
    f, y = f[use], abs(item["fft_fid"][use])
    if len(f) < 3 or y.max() == 0:
        return []
    df = f[1]-f[0]
    idx, props = find_peaks(y, prominence=opts["threshold"]*y.max()/100,
                            distance=max(1., opts["spacing"]/1000/df), width=(None, None))
    found = [dict(f0=float(f[j]), height=float(y[j]), FWHM_mHz=float(w*df*1000),
                  prominence=float(prom))
             for j, w, prom in zip(idx, props["widths"], props["prominences"])]
    return sorted(found, key=lambda a: -a["prominence"])[:64]


def track(items, req):
    from scipy.optimize import linear_sum_assignment

    opts = req["tracking"]
    n, jump = opts["count"], opts["jump"]/1000.
    if not 1 <= n <= 12 or jump <= 0:
        raise ValueError("Check track count and maximum step.")
    groups = {}
    for i, item in items:
        groups.setdefault(req["channel_ids"][i] if req.get("channel_ids") else i % req["channels"], []).append((i, candidates(item, req["regions"]["track"], opts)))
    rows = []
    for group in groups.values():
        # Anchor at the most prominent complete set, then walk both directions.
        def score(pair):
            p = pair[1][:n]
            return len(p), sum(a["prominence"] for a in p)
        start = max(range(len(group)), key=lambda j: score(group[j]))
        anchor = sorted(group[start][1][:n], key=lambda a: a["f0"])
        for direction in (1, -1):
            last = [a["f0"] for a in anchor]
            for j in range(start, len(group) if direction > 0 else -1, direction):
                if j == start and direction == -1:
                    continue
                i, found = group[j]
                peaks = [None]*n
                notes = []
                if found and last:
                    delta = np.abs(np.subtract.outer(last, [a["f0"] for a in found]))
                    # Dummy assignments permit a track to be absent in any row.
                    cost = np.where(delta <= jump, delta, 10*jump)
                    cost = np.column_stack([cost, np.full((len(last), len(last)), 1.01*jump)])
                    for k, col in zip(*linear_sum_assignment(cost)):
                        if col >= len(found):
                            continue
                        # Avoid giving an unresolved single maximum the identity of
                        # either member of a pair when both tracks are equally close.
                        if len(found) < len(last) and np.sum(
                                np.abs(delta[:, col]-delta[k, col]) < jump*.12) > 1:
                            notes.append("Ambiguous merged peak")
                            continue
                        peaks[k] = found[col]
                        last[k] = found[col]["f0"]
                        if (np.sum(delta[k] < delta[k, col]+jump*.12) > 1 or
                                np.sum(delta[:, col] < delta[k, col]+jump*.12) > 1):
                            notes.append(f"P{k+1} ambiguous")
                if any(a is None for a in peaks):
                    notes.append("Unresolved or outside step limit")
                present = [a["f0"] for a in peaks if a]
                if present != sorted(present):
                    notes.append("Check crossing")
                rows.append(peak_stats(dict(index=i, components=peaks, notes=notes)))
    return sorted(rows, key=lambda r: r["index"])


def fit_row(i, f, y, components, rms, notes=None):
    parts = [kernel.lorentzian(f, c["f0"], c["A"], c["gamma"], c["p0"]) for c in components]
    total = sum(parts)
    for c, part in zip(components, parts):
        c["height"] = float(np.max(np.abs(part)))
        c["curve"] = pairs(f, part)
    return peak_stats(dict(index=i, components=components, rms=rms, notes=notes or [],
                           curve=pairs(f, total, 6000), residual=pairs(f, y-total)))


def global_fit(items, req):
    from scipy.optimize import least_squares

    opts, guesses = req["global"], sorted(req["guesses"], key=lambda g: g["f0"])
    lo, hi = req["regions"]["fit"]
    if len(items) < 2 or not guesses or not all(lo < g["f0"] < hi for g in guesses):
        raise ValueError("Select multiple traces and peaks inside the fit interval.")
    x = np.asarray([req["x"][i] for i, _ in items])
    if opts["centers"] == "Linear" and np.ptp(x) == 0:
        raise ValueError("Linear centers need distinct X values.")
    t = (x-x.min())/(np.ptp(x) or 1)
    spectra = []
    for i, item in items:
        f = item["f_axis"]
        mask = (f >= lo) & (f <= hi)
        y = (item["fft_fid"][mask]*np.exp(1j*np.deg2rad(req["phase"]))).real
        if len(y) < max(8, 4*len(guesses)):
            raise ValueError("Widen the fit region to include more bins.")
        spectra.append((i, f[mask], y))
    df = max(f[1]-f[0] for _, f, _ in spectra)
    start, low, high, ids = [], [], [], {}
    def param(key, init, lower, upper):
        if key not in ids:
            ids[key] = len(start)
            start.append(float(np.clip(init, lower, upper)))
            low.append(lower)
            high.append(upper)
        return ids[key]

    raw = []
    for k, (_, f, y) in enumerate(spectra):
        peak_set = []
        for j, g in enumerate(guesses):
            center = g["f0"]
            radius = opts["radius"]/1000
            left, right = max(lo, center-radius), min(hi, center+radius)
            if right <= left:
                raise ValueError("Check the center bounds.")
            mode = opts["centers"]
            c = param(("center", j, k if mode == "Free" else -1), center, left, right)
            end = param(("end", j), center, left, right) if mode == "Linear" else c
            width = (g.get("FWHM_mHz") or df*3000)/1000
            w = param(("width", j, -1 if opts["width"] else k), width, df*.2, hi-lo)
            phase = g.get("p0") or 0.
            p = param(("phase", j, -1 if opts["phase"] else k), phase, -720., 720.)
            area = g.get("I_0")
            amp = area/(4*np.pi) if area is not None else y[np.argmin(abs(f-center))]*width/2
            amp_limit = max(np.max(abs(y))*(hi-lo)*20, 1e-10)
            a = param(("amp", j, k), amp, -amp_limit, amp_limit)
            peak_set.append((c, end, w, p, a))
        raw.append(peak_set)
    def values(v, k, j):
        c, end, w, p, a = raw[k][j]
        center = guesses[j]["f0"] if opts["centers"] == "Locked" else (1-t[k])*v[c]+t[k]*v[end]
        return center, v[a], v[w], v[p]
    # Remove fixed centers from the optimizer so the covariance stays meaningful.
    active = np.ones(len(start), dtype=bool)
    if opts["centers"] == "Locked":
        for key, idx in ids.items():
            if key[0] == "center":
                active[idx] = False
    def unpack(z):
        v = np.array(start)
        v[active] = z
        return v
    def residual(z):
        v = unpack(z)
        return np.concatenate([sum(kernel.lorentzian(f, *values(v, k, j))
                                   for j in range(len(guesses))) - y
                               for k, (_, f, y) in enumerate(spectra)])
    if sum(len(s[1]) for s in spectra)*active.sum() > 15_000_000 or active.sum() > 600:
        raise ValueError("Reduce the fit band or the number of traces / peaks for the joint solve.")
    result = least_squares(residual, np.array(start)[active], x_scale="jac",
                           bounds=(np.array(low)[active], np.array(high)[active]), max_nfev=500)
    if not result.success:
        raise ValueError("Global fit did not converge. Check guesses and constraints.")
    v = unpack(result.x)
    jac = result.jac
    notes = []
    cov = None
    if np.any(result.active_mask):
        notes.append("A parameter reached a bound")
    if len(result.fun) > len(result.x) and np.linalg.matrix_rank(jac) == len(result.x):
        cov = np.zeros((len(v), len(v)))
        inverse = np.linalg.pinv(jac)
        cov[np.ix_(active, active)] = inverse @ inverse.T * (result.fun @ result.fun)/(len(result.fun)-len(result.x))
    else:
        notes.append("Rank deficient — uncertainties unavailable")
    rows = []
    for k, (i, f, y) in enumerate(spectra):
        comps = []
        for j, (c, end, w, p, a) in enumerate(raw[k]):
            component = kernel.normalize_lorentzian_parameters(*values(v, k, j))
            if cov is not None:
                gradient = np.zeros(len(v))
                gradient[c] += 1-t[k]
                gradient[end] += t[k]
                component.update(se_f0=float(np.sqrt(max(0, gradient @ cov @ gradient))),
                                 se_width=float(1000*np.sqrt(cov[w,w])),
                                 se_phase=float(np.sqrt(cov[p,p])),
                                 se_I0=float(4*np.pi*np.sqrt(cov[a,a])))
            comps.append(component)
        fit = sum(kernel.lorentzian(f, *values(v, k, j)) for j in range(len(guesses)))
        rows.append(fit_row(i, f, y, comps, float(np.sqrt(np.mean((fit-y)**2))), notes))
    return rows

