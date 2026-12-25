#!/usr/bin/env python3
"""kin.py a b: how closely b follows a, bar by bar: harmony, melody, time."""
import sys, numpy as np, librosa, warnings; warnings.filterwarnings("ignore")
a, b = [librosa.load(f, sr=22050, mono=True)[0] for f in sys.argv[1:3]]
n = min(len(a), len(b)); a, b = a[:n], b[:n]; hop = 512; sr = 22050
ca, cb = [librosa.feature.chroma_cqt(y=librosa.effects.harmonic(x, margin=2), sr=sr, hop_length=hop) for x in (a, b)]
def cos(x, y): return (x * y).sum(0) / (np.linalg.norm(x, axis=0) * np.linalg.norm(y, axis=0) + 1e-9)
sm = lambda c: librosa.decompose.nn_filter(c) if False else np.apply_along_axis(lambda v: np.convolve(v, np.ones(9) / 9, "same"), 1, c)
A, B = sm(ca), sm(cb)
best = max((cos(A, np.roll(B, k, 0)).mean(), k) for k in range(12))
print("harmony match, as is %.3f; best after transposing by %d: %.3f" % (cos(A, B).mean(), best[1], best[0]))
rng = np.random.default_rng(0); sh = [cos(A, np.roll(B, int(s), 1)).mean() for s in rng.integers(80, A.shape[1] - 80, 40)]
print("   by chance (same pieces, slipped in time) %.3f +- %.3f" % (np.mean(sh), np.std(sh)))
oa, ob = [librosa.onset.onset_strength(y=x, sr=sr, hop_length=hop) for x in (a, b)]
oa, ob = oa - oa.mean(), ob - ob.mean()
c = np.correlate(ob, oa, "full"); lag = np.arange(-len(oa) + 1, len(ob)); near = np.abs(lag) < 60
print("   hits line up best at %+.0f ms (%.2f)" % (lag[near][np.argmax(c[near])] * hop / sr * 1000, c[near].max() / np.sqrt((oa ** 2).sum() * (ob ** 2).sum())))
