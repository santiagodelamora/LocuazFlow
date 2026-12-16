"""Adds pink-ish noise at a given SNR (dB) to a WAV file.

Usage: python3 add_noise.py IN.wav OUT.wav SNR_DB
"""
import sys, wave, numpy as np
src, dst, snr_db = sys.argv[1], sys.argv[2], float(sys.argv[3])
with wave.open(src) as w:
    rate = w.getframerate(); x = np.frombuffer(w.readframes(w.getnframes()), np.int16).astype(np.float32) / 32768
rng = np.random.default_rng(7)
white = rng.standard_normal(len(x) + 4096).astype(np.float32)
# Pink-ish noise: sum of white noise smoothed at several time scales.
pink = sum(np.convolve(white, np.ones(k) / np.sqrt(k), "same") for k in (1, 4, 16, 64, 256))[: len(x)]
speech = x[np.abs(x) > 0.01]
p_signal = np.mean(speech ** 2); p_noise = np.mean(pink ** 2)
y = x + pink * np.sqrt(p_signal / (p_noise * 10 ** (snr_db / 10)))
y = np.clip(y, -1, 1)
with wave.open(dst, "wb") as w:
    w.setnchannels(1); w.setsampwidth(2); w.setframerate(rate); w.writeframes((y * 32767).astype(np.int16).tobytes())
