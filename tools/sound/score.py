#!/usr/bin/env python3
"""score.py [--bpm N] [--beats 4] [--png out.png] file...: what a bandleader would want to know about a piece."""
import sys, argparse, numpy as np, librosa, pyloudnorm, warnings
warnings.filterwarnings("ignore")
N = ["C","C#","D","Eb","E","F","F#","G","G#","A","Bb","B"]
MAJ = np.array([6.35,2.23,3.48,2.33,4.38,4.09,2.52,5.19,2.39,3.66,2.29,2.88])
MIN = np.array([6.33,2.68,3.52,5.38,2.60,3.53,2.54,4.75,3.98,2.69,3.34,3.17])
def key(c):
    s = []
    for k in range(12):
        for nm, p in (("major", MAJ), ("minor", MIN)):
            s.append((np.corrcoef(np.roll(p, k), c)[0, 1], f"{N[k]} {nm}"))
    s.sort(reverse=True); return s[:3]
def grid(on, sr, hop, bpm0, span=0.03):
    """the exact tempo and phase that best line up with the hits"""
    t = np.arange(len(on)) * hop / sr
    best = (-1, 0, 0)
    for bpm in np.linspace(bpm0 * (1 - span), bpm0 * (1 + span), 241):
        w = 2 * np.pi * bpm / 60
        z = (on * np.exp(-1j * w * t)).sum()
        # eighths too, so a tempo that only fits half the hits does not win
        z2 = (on * np.exp(-2j * w * t)).sum()
        m = abs(z) + 0.5 * abs(z2)
        if m > best[0]: best = (m, bpm, (np.angle(z) / w) % (60 / bpm))
    return best[1], best[2], best[0] / (on.sum() * 1.5 + 1e-9)
TRI = {}
for r in range(12):
    for nm, iv in (("", (0, 4, 7)), ("m", (0, 3, 7))):
        v = np.zeros(12); v[[(r + i) % 12 for i in iv]] = 1; TRI[N[r] + nm] = v / np.linalg.norm(v)
def chord(c):
    c = c / (np.linalg.norm(c) + 1e-9)
    return max(TRI, key=lambda k: TRI[k] @ c)
def study(f, bpm=None, beats=4):
    y, sr = librosa.load(f, sr=44100, mono=False); 
    if y.ndim == 1: y = np.stack([y, y])
    m = y.mean(0); hop = 512; d = {}
    d["secs"] = len(m) / sr
    d["lufs"] = pyloudnorm.Meter(sr).integrated_loudness(y.T)
    d["peak"] = 20 * np.log10(np.abs(y).max() + 1e-9)
    on = librosa.onset.onset_strength(y=m, sr=sr, hop_length=hop); on = np.maximum(on - np.median(on), 0)
    guess = bpm or float(np.atleast_1d(librosa.feature.tempo(onset_envelope=on, sr=sr, hop_length=hop))[0])
    d["bpm"], d["phase"], d["tight"] = grid(on, sr, hop, guess)
    ha = librosa.effects.harmonic(m, margin=2)
    ch = librosa.feature.chroma_cqt(y=ha, sr=sr, hop_length=hop, tuning=0)
    d["tuning"] = librosa.estimate_tuning(y=ha, sr=sr)
    d["key"] = key(ch.mean(1))
    # which beat is the one: where the low end lands
    lo = librosa.feature.melspectrogram(y=m, sr=sr, hop_length=hop, n_mels=40, fmin=30, fmax=180).sum(0)
    lon = np.maximum(np.diff(np.log(lo + 1e-6), prepend=0), 0)
    B = 60 / d["bpm"]; n = int((d["secs"] - d["phase"]) / B)
    fr = lambda t: int(np.clip(t * sr / hop, 0, ch.shape[1] - 1))
    bc = np.array([ch[:, fr(d["phase"] + i * B):fr(d["phase"] + (i + 1) * B) + 1].mean(1) for i in range(n)])
    nov = np.array([0] + [1 - bc[i] @ bc[i - 1] / (np.linalg.norm(bc[i]) * np.linalg.norm(bc[i - 1]) + 1e-9) for i in range(1, n)])
    d["one"] = int(np.argmax([nov[k::beats].mean() for k in range(beats)]))
    first = d["phase"] + d["one"] * B; bar = beats * B; nb = int((d["secs"] - first) / bar + .02)
    d["first"] = first
    bars = [ch[:, fr(first + i * bar):fr(first + (i + 1) * bar)].mean(1) for i in range(nb)]
    d["chords"] = [chord(c) for c in bars]
    e = lambda a, b: 10 * np.log10((m[int(a * sr):int(b * sr)] ** 2).mean() + 1e-12)
    d["level"] = [round(e(first + i * bar, min(d["secs"], first + (i + 1) * bar))) for i in range(nb)]
    d["ends"] = (round(e(0, .5)), round(e(d["secs"] - .5, d["secs"])))
    # the best place to jump back: same harmony, same timbre, whole bars apart
    mf = librosa.feature.mfcc(y=m, sr=sr, hop_length=hop, n_mfcc=20)
    feat = [np.concatenate([mf[1:, fr(first + i * bar):fr(first + (i + 1) * bar)].mean(1) / 20, 3 * bars[i]]) for i in range(nb)]
    loops = []
    for a in range(nb):
        for b in range(a + 8, nb):
            loops.append((np.linalg.norm(feat[a] - feat[b]), a, b))
    d["loops"] = sorted(loops)[:4]
    return d, y, sr
if __name__ == "__main__":
    ap = argparse.ArgumentParser(); ap.add_argument("--bpm", type=float); ap.add_argument("--beats", type=int, default=4); ap.add_argument("files", nargs="+")
    a = ap.parse_args()
    for f in a.files:
        d, y, sr = study(f, a.bpm, a.beats)
        print(f"== {f.split('/')[-1]}  {d['secs']:.2f}s  {d['lufs']:.1f} LUFS  peak {d['peak']:.1f}  tempo {d['bpm']:.2f} (tight {d['tight']:.2f})  tuning {d['tuning']*100:+.0f} cents")
        print("   key", ", ".join(f"{k} {s:.2f}" for s, k in d["key"]), "| first bar at %.3f s" % d["first"], "| ends", d["ends"])
        print("   chords", " ".join(d["chords"])); print("   level ", " ".join(map(str, d["level"])))
        print("   loops ", ", ".join(f"bar {x}->{z} ({s:.2f})" for s, x, z in d["loops"]))
