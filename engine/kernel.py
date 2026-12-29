"""Numerical routines preserved from the supplied data_viewer_web.py."""
from pathlib import Path
from functools import lru_cache

import h5py
import numpy as np


def lorentzian(f, f0, A, gamma, p0):
    """Phase-sensitive Lorentzian using gamma as the FWHM."""
    p0_rad = np.deg2rad(p0)
    delta_f = np.asarray(f) - f0
    return A / (gamma ** 2 / 4 + delta_f ** 2) * (
        gamma / 2 * np.cos(p0_rad) - delta_f * np.sin(p0_rad)
    )


def multi_lorentzian(f, *parameters):
    """Sum Lorentzians encoded as repeated (f0, A, gamma, p0) groups."""
    result = np.zeros_like(np.asarray(f), dtype=float)
    for index in range(0, len(parameters), 4):
        result += lorentzian(f, *parameters[index:index + 4])
    return result


def normalize_lorentzian_parameters(f0, A, gamma, p0):
    if A < 0:
        A *= -1
        p0 += 180
    if gamma < 0:
        gamma *= -1
        p0 += 180
    p0 = p0 % 360
    if p0 > 180:
        p0 -= 360
    return {
        "f0": float(f0),
        "A": float(A),
        "gamma": float(gamma),
        "p0": float(p0),
        "I_0": float(A * 4 * np.pi),
        "FWHM_mHz": float(gamma * 1000),
    }


def _optional_float(value):
    if value is None or value == "":
        return None
    return float(value)


def fit_multi_lorentzian(f, y, peak_positions, initial_guesses):
    """Robustly fit all selected peaks at once and return normalized components."""
    from scipy.optimize import least_squares

    f = np.asarray(f, dtype=float)
    y = np.asarray(y, dtype=float)
    finite = np.isfinite(f) & np.isfinite(y)
    f = f[finite]
    y = y[finite]
    if len(f) < max(8, 4 * len(peak_positions)):
        raise ValueError("The selected fit range contains too few finite data points.")

    order = np.argsort(f)
    f = f[order]
    y = y[order]
    fit_span = float(f[-1] - f[0])
    if fit_span <= 0:
        raise ValueError("The fitting range must have a positive width.")

    frequency_step = float(np.median(np.diff(f)))
    min_gamma = max(abs(frequency_step) * 0.2, fit_span * 1e-7, 1e-12)
    default_gamma = max(abs(frequency_step) * 5, fit_span / max(20 * len(peak_positions), 20))
    max_gamma = max(fit_span, default_gamma * 2)
    local_half_width = max(default_gamma * 3, abs(frequency_step) * 3)
    signal_scale = max(float(np.nanmax(np.abs(y))), float(np.nanstd(y)), 1e-12)
    max_A = max(signal_scale * max_gamma * 20, 1e-12)

    initial = []
    lower = []
    upper = []
    for clicked_f0, guess in zip(peak_positions, initial_guesses):
        f0_guess = _optional_float(guess.get("f0"))
        if f0_guess is None:
            f0_guess = float(clicked_f0)
        f0_guess = float(np.clip(f0_guess, f[0], f[-1]))

        gamma_guess = _optional_float(guess.get("FWHM_mHz"))
        gamma_guess = default_gamma if gamma_guess is None else abs(gamma_guess) / 1000
        gamma_guess = float(np.clip(gamma_guess, min_gamma, max_gamma))

        nearby = np.abs(f - f0_guess) <= local_half_width
        local_y = y[nearby] if np.any(nearby) else y
        peak_y = float(y[np.argmin(np.abs(f - f0_guess))] - np.median(local_y))

        phase_guess = _optional_float(guess.get("p0"))
        if phase_guess is None:
            phase_guess = 0.0 if peak_y >= 0 else 180.0

        integral_guess = _optional_float(guess.get("I_0"))
        if integral_guess is None:
            A_guess = peak_y * gamma_guess / 2
        else:
            A_guess = integral_guess / (4 * np.pi)
        A_guess = float(np.clip(A_guess, -max_A * 0.95, max_A * 0.95))

        initial.extend([f0_guess, A_guess, gamma_guess, phase_guess])
        lower.extend([f[0], -max_A, min_gamma, -720.0])
        upper.extend([f[-1], max_A, max_gamma, 720.0])

    residual_scale = max(float(np.nanmedian(np.abs(y - np.nanmedian(y)))), signal_scale * 1e-3, 1e-12)
    result = least_squares(
        lambda params: multi_lorentzian(f, *params) - y,
        x0=np.asarray(initial),
        bounds=(np.asarray(lower), np.asarray(upper)),
        loss="soft_l1",
        f_scale=residual_scale,
        x_scale="jac",
        max_nfev=20000,
    )
    if not result.success or not np.all(np.isfinite(result.x)):
        raise RuntimeError(result.message or "The optimizer did not converge.")

    components = []
    for index in range(0, len(result.x), 4):
        components.append(normalize_lorentzian_parameters(*result.x[index:index + 4]))
    components.sort(key=lambda component: component["f0"])
    return components, float(np.sqrt(np.mean(result.fun ** 2)))


def preview_lorentzian_components(f, y, peak_positions, initial_guesses):
    """Convert displayed guesses into directly plottable Lorentzian parameters."""
    f = np.asarray(f, dtype=float)
    y = np.asarray(y, dtype=float)
    finite = np.isfinite(f) & np.isfinite(y)
    f, y = f[finite], y[finite]
    if len(f) < 2:
        raise ValueError("The selected fit range contains too few finite data points.")
    order = np.argsort(f)
    f, y = f[order], y[order]
    fit_span = float(f[-1] - f[0])
    if fit_span <= 0:
        raise ValueError("The fitting range must have a positive width.")

    frequency_step = float(np.median(np.diff(f)))
    default_gamma = max(abs(frequency_step) * 5, fit_span / max(20 * len(peak_positions), 20))
    local_half_width = max(default_gamma * 3, abs(frequency_step) * 3)
    components = []
    for clicked_f0, guess in zip(peak_positions, initial_guesses):
        f0 = _optional_float(guess.get("f0"))
        f0 = float(clicked_f0) if f0 is None else float(np.clip(f0, f[0], f[-1]))
        fwhm = _optional_float(guess.get("FWHM_mHz"))
        gamma = default_gamma if fwhm is None else max(abs(fwhm) / 1000, 1e-12)
        nearby = np.abs(f - f0) <= local_half_width
        local_y = y[nearby] if np.any(nearby) else y
        peak_y = float(y[np.argmin(np.abs(f - f0))] - np.median(local_y))
        p0 = _optional_float(guess.get("p0"))
        p0 = (0.0 if peak_y >= 0 else 180.0) if p0 is None else p0
        integral = _optional_float(guess.get("I_0"))
        A = peak_y * gamma / 2 if integral is None else integral / (4 * np.pi)
        components.append({
            "f0": f0,
            "A": float(A),
            "gamma": float(gamma),
            "p0": float(p0),
            "I_0": float(A * 4 * np.pi),
            "FWHM_mHz": float(gamma * 1000),
        })
    return components


@lru_cache(maxsize=256)
def read_hdf5_file(filepath):
    with h5py.File(filepath, "r") as file:
        sampling_rate = float(file.attrs["sampling_rate"])
        keys = [key for key in file.keys() if key != "exp_config"]
        raw_data = {key: file[key][:] for key in keys}

    return {
        "sampling_rate": sampling_rate,
        "keys": keys,
        "raw_data": raw_data,
    }


def padded_savgol_filter(data, window_length, ave_samples):
    """Smooth a trace with constant edge padding based on local endpoint averages."""
    from scipy.signal import savgol_filter

    ave_samples = min(max(int(ave_samples), 1), len(data))
    left_val = np.mean(data[:ave_samples])
    right_val = np.mean(data[-ave_samples:])
    padded_data = np.pad(data, 1, mode="constant", constant_values=(left_val, right_val))
    filtered_padded = savgol_filter(padded_data, window_length=window_length, polyorder=3, mode="nearest")
    return filtered_padded[1:-1]


def process_signal(raw, sampling_rate, params):
    fid = prepare_fid(raw, sampling_rate, params)
    return transform(fid, sampling_rate, params)


def prepare_fid(raw, sampling_rate, params):
    fid = raw / 2.7 / params["cal_factor"] * 1000 if params["rescale_data"] else raw.copy()

    ini_cut_samples = int(params["ini_cut"] * sampling_rate)
    if ini_cut_samples > 0:
        fid = fid[ini_cut_samples:]

    if params["savgol_dc_block"]:
        window_length = max(int(round(params["savgol_window_seconds"] * sampling_rate)), 5)
        if window_length % 2 == 0:
            window_length += 1
        if window_length > len(fid) + 2:
            raise ValueError("Savitzky–Golay window is longer than the selected trace.")

        ave_samples = int(round(params["savgol_edge_seconds"] * sampling_rate))
        baseline = padded_savgol_filter(fid, window_length, ave_samples)
        fid = fid - baseline

    if params["DC_removing"]:
        ave_samples = int(params["ave_time"] * sampling_rate)
        if ave_samples > 0 and ave_samples < len(fid):
            fid = fid - np.mean(fid[-ave_samples:])

    mvg_samples = int(round(params["window_size"] * sampling_rate) / 1000)
    if mvg_samples > 1:
        fid = np.convolve(fid, np.ones(mvg_samples) / mvg_samples, mode="valid")

    return fid


def transform(fid, sampling_rate, params):
    zf_length = max(len(fid) * params["ZF"], 1)
    fft_fid = np.fft.rfft(fid, n=zf_length) / sampling_rate

    p0_rad = params["p0"] * np.pi / 180
    fft_fid *= np.exp(1j * p0_rad)

    t = np.arange(len(fid)) / sampling_rate
    f_axis = np.fft.rfftfreq(zf_length, 1 / sampling_rate)

    return {
        "t": t,
        "fid": fid,
        "sampling_rate": sampling_rate,
        "f_axis": f_axis,
        "fft_fid": fft_fid,
    }


def get_params(cal_factor, flags, ini_cut, ave_time, window_size, zf, phase, savgol_window_seconds, savgol_edge_seconds):
    flags = flags or []
    return {
        "cal_factor": float(cal_factor),
        "DC_removing": "dc" in flags,
        "savgol_dc_block": "savgol_dc" in flags,
        "savgol_window_seconds": float(savgol_window_seconds),
        "savgol_edge_seconds": float(savgol_edge_seconds),
        "ini_cut": float(ini_cut),
        "ave_time": float(ave_time),
        "window_size": int(window_size),
        "ZF": int(zf),
        "p0": float(phase),
        "rescale_data": "rescale" in flags,
    }


def prepare_processed_items(files, selected_keys, params):
    processed_items = []
    labels = []
    base_params = params.copy()
    base_params["p0"] = 0.0

    for filepath in files:
        data = read_hdf5_file(filepath)
        for key in selected_keys:
            if key not in data["keys"]:
                continue
            processed_items.append(process_signal(data["raw_data"][key], data["sampling_rate"], base_params))
            labels.append(f"{Path(filepath).name} / {key}")

    return processed_items, labels
