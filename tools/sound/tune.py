#!/usr/bin/env python3
"""tune.py file [lo hi]: write down the melody a voice or lead sings, and say how much of it is Bonk's lullaby."""
import sys, numpy as np, librosa, warnings; warnings.filterwarnings("ignore")
NAMES = "C C# D Eb E F F# G G# A Bb B".split()
ST = dict(C=0, D=2, E=4, F=5, G=7, A=9, B=11)
def read(s):
    out = []
    for w in s.split():
        if w == "|": continue
        n, _, l = w.partition(":"); l = float(l) if l else 1.0
        out.append((None if n == "-" else ST[n[0]] + 12 * (int(n[-1]) + 1), l))
    return out
VERSE = read("G4 | E5 D5 C5 | D5 C5 A4 | G4 E4:2 | -:2 G4 | E5 D5 C5 | C5 B4 C5 | D5:3 | -:2 G4 | E5 D5 C5 | D5 C5 A4 | G4 E4:2 | -:2 G4 | A4 D5 C5 | B4 A4 B4 | C5:3")
CHORUS = read("G4:3 | C5:3 | A4:3 | D5:3 | B4 B4 B4 | B4 A4 B4 | C5:2 D5 | E5:3 | G4:3 | C5:3 | A4:3 | D5:3 | B4 B4 B4 | B4 A4 B4 | C5:3")
def track(f, lo=75, hi=700):
    y, sr = librosa.load(f, sr=22050, mono=True)
    y = librosa.effects.harmonic(y, margin=1.5)
    p, v, c = librosa.pyin(y, fmin=lo, fmax=hi, sr=sr, frame_length=2048, hop_length=256)
    m = librosa.hz_to_midi(p); m[~v] = np.nan
    return m, sr / 256
def notes(m, fps):
    r = np.round(m); out = []; i = 0
    while i < len(r):
        if np.isnan(r[i]): i += 1; continue
        j = i
        while j < len(r) and (r[j] == r[i] or np.isnan(r[j]) and j - i < 3): j += 1
        if j - i > 0.09 * fps: out.append((i / fps, (j - i) / fps, int(r[i])))
        i = j
    return out
def follow(m, sheet, fps):
    """best fit of the sheet anywhere in the take, any key, any speed"""
    x = m[~np.isnan(m)]; best = (0, 0, 0, 0)
    full = np.array([n for n, l in sheet for _ in range(int(l * 4))], dtype=object)
    for spb in np.arange(0.35, 1.3, 0.025):
        k = np.array([full[int(i / fps / spb * 4)] if i / fps / spb * 4 < len(full) else None for i in range(int(len(full) / 4 * spb * fps))], dtype=object)
        on = np.array([a is not None for a in k]); kk = np.array([a if a is not None else 0 for a in k], float)
        for s in range(0, max(1, len(m) - len(k)), 6):
            seg = m[s:s + len(k)]; ok = on[:len(seg)] & ~np.isnan(seg)
            if ok.sum() < 0.45 * on.sum(): continue
            d = seg[ok] - kk[:len(seg)][ok]; t = np.median(d); e = np.abs((d - t + 6) % 12 - 6) < 0.8
            sc = e.sum() / on.sum()
            if sc > best[0]: best = (sc, s / fps, 60 / spb, t)
    return best
if __name__ == "__main__":
    f = sys.argv[1]; lo, hi = (float(sys.argv[2]), float(sys.argv[3])) if len(sys.argv) > 3 else (75, 700)
    m, fps = track(f, lo, hi)
    ns = notes(m, fps)
    print(" ".join(f"{NAMES[n % 12]}{n // 12 - 1}:{d:.2f}" for t, d, n in ns)[:900])
    rng = np.random.default_rng(4)
    for nm, sh in (("verse", VERSE), ("chorus", CHORUS)):
        b = follow(m, sh, fps); ctl = []
        for _ in range(3):
            p = [n for n, l in sh if n]; rng.shuffle(p); it = iter(p); ctl.append(follow(m, [(next(it) if n else None, l) for n, l in sh], fps)[0])
        print(f"{nm}: {b[0]*100:.0f}% of the tune, from {b[1]:.1f} s at {b[2]:.0f} bpm, {b[3]:+.1f} semitones (scrambled tune: {np.mean(ctl)*100:.0f}%)")
