"""small.py: mastering for the speakers people really have. A laptop has two loudspeakers the size of a coin and plays nothing
below about 250 Hz, so a thud that is all thud is a sound nobody hears. `carry` gives such a sound what a big one has when it
is heard through a wall: the overtones of its own bass (the ear hears those and fills in the note underneath), and takes a
little of the bass away to make the room. A sound that comes across already is handed back untouched."""
import numpy as np
from scipy import signal
import kit
HP = signal.butter(4, 250, "high", fs=kit.SR, output="sos")
def lost(x):
    """decibels of its loudness that a laptop throws away"""
    return kit.loudness(x) - kit.loudness(signal.sosfilt(HP, x))
def carry(x, allow=5.5, most=9.0):
    """at most `allow` dB lost on a laptop, if that can be had with overtones no louder than the sound itself"""
    before = lost(x)
    if before <= allow or x.shape[1] < 64: return x, before, before
    low = signal.sosfiltfilt(signal.butter(2, 260, "low", fs=kit.SR, output="sos"), x)
    e = np.maximum(signal.fftconvolve(np.abs(low).max(0), np.hanning(1323) / np.hanning(1323).sum(), "same"), 1e-5)
    z = low / e                                                        # (its own shape, whatever its level: the dirt follows it down)
    warm = np.tanh(2.6 * z + 0.5) - np.tanh(0.5)                       # both kinds of overtone: the odd ones growl, the even ones are warm
    warm = signal.sosfilt(signal.butter(2, [240, 1500], "band", fs=kit.SR, output="sos"), warm * e)
    shelf = lambda y, d: y + (kit.db(-d) - 1) * signal.sosfiltfilt(signal.butter(1, 170, "low", fs=kit.SR, output="sos"), y)
    lo, hi = 0.0, 1.0
    def at(k): return shelf(x, most * k) + warm * (1.6 * k)
    if lost(at(1.0)) > allow: lo = 1.0
    else:
        for _ in range(12):
            k = (lo + hi) / 2
            if lost(at(k)) > allow: lo = k
            else: hi = k
        lo = hi
    y = at(lo); y *= kit.peak(x) / max(kit.peak(y), 1e-9)
    return y, before, lost(y)
