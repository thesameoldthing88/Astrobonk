"""kit.py: the cutting room. Everything a lane needs to turn raw takes (gen/<id>.mp3) into finished recordings
(out/<name>_<take>.wav + lanes/<lane>.json). Audio is a float64 array (2, frames) at 44.1 kHz; times are seconds,
levels decibels, pitches semitones. Write one script per lane in cut/, so the whole lane can be cut again from scratch.

    from kit import *
    L = Lane("fight")
    a = gen("ngR7vG5yTxbfFGTTrk7x"); b = gen("cRM9ch1OXGT7bNQKIrO4")
    x = mix((trim(b), 0, 0), (varispeed(trim(a), -3), 0.004, -6))     # b's attack over a's tone, 3 semitones lower
    L.put("bonk", 0, tidy(x), ids=["ngR7...", "cRM9..."], why="dry wood with a hollow ring under it")
    L.done()                                                            # writes lanes/fight.json and prints a table
"""
import glob, json, os, subprocess, sys, numpy as np
from scipy import signal
SR = 44100
ROOT = os.path.dirname(os.path.abspath(__file__))
OUT, GEN = os.path.join(ROOT, "out"), os.path.join(ROOT, "gen")

# ---- in and out -------------------------------------------------------------------------------
def load(path):
    r = subprocess.run(["ffmpeg", "-v", "error", "-i", path, "-f", "f32le", "-ac", "2", "-ar", str(SR), "-"], capture_output=True)
    if r.returncode: raise SystemExit(f"cannot read {path}: {r.stderr.decode()[:300]}")
    return np.frombuffer(r.stdout, "<f4").reshape(-1, 2).T.astype(np.float64).copy()
def gen(gid):
    """a raw take, by its generation id"""
    f = glob.glob(os.path.join(GEN, gid + ".*"))
    if not f: raise SystemExit(f"{gid} is not in gen/: poll its session, then run tools/fetch.py")
    return load(f[0])
def save(x, path):
    import soundfile as sf
    sf.write(path, np.clip(x, -1, 1).T, SR, subtype="PCM_24")

# ---- measuring --------------------------------------------------------------------------------
def db(d): return 10 ** (d / 20)
def peak(x): return float(np.abs(x).max()) if x.size else 0.0
def secs(x): return x.shape[1] / SR
def kweight(x):
    y = signal.lfilter([1.53084123, -2.65097999, 1.16907907], [1, -1.66365511, 0.71259543], x)
    return signal.lfilter([1, -2, 1], [1, -1.98916967, 0.98919903], y)
def loudness(x, win=0.1):
    """how loud it sounds: its loudest tenth of a second, K-weighted, in LUFS. The game sets every effect's level by exactly this."""
    e = (kweight(x) ** 2).sum(0); n = int(win * SR)
    c = np.concatenate([[0], np.cumsum(e), ])
    if len(e) < n: return -0.691 + 10 * np.log10(c[-1] / n + 1e-12)
    return -0.691 + 10 * np.log10((c[n:] - c[:-n]).max() / n + 1e-12)
def env(x, ms=2.0):
    k = max(1, int(ms / 1000 * SR)); return np.sqrt(signal.fftconvolve((x ** 2).mean(0), np.ones(k) / k, "same").clip(0))
def onset(x, floor=-40):
    e = env(x); i = np.nonzero(e > e.max() * db(floor))[0]; return i[0] / SR if len(i) else 0.0
def root(x, lo=60, hi=4200):
    """the pitch of a single note: (midi number with decimals, how sure 0..1). Percussive noise gives a low confidence."""
    import librosa
    m = x.mean(0); a = int((onset(x, -20) + 0.02) * SR); m = m[a:a + int(1.2 * SR)]
    if len(m) < 2048: m = np.pad(m, (0, 2048 - len(m)))
    p, v, c = librosa.pyin(m, fmin=lo, fmax=hi, sr=SR, frame_length=4096, hop_length=256)
    ok = ~np.isnan(p)
    if ok.sum() < 4: return None, 0.0
    return float(np.median(librosa.hz_to_midi(p[ok]))), float(np.nanmean(c[ok]) if ok.any() else 0) * float(ok.mean())
def facts(x):
    m = x.mean(0); e = env(x); pk = peak(x); top = int(np.argmax(e)); on = onset(x, -30)
    f, p = signal.welch(m, SR, nperseg=min(4096, max(256, len(m)))); p = p + 1e-20; q = np.cumsum(p) / p.sum()
    tail = np.nonzero(e > e.max() * db(-50))[0]
    side = ((x[0] - x[1]) ** 2).mean() / ((x ** 2).mean() * 2 + 1e-15)
    return dict(secs=secs(x), on=on * 1000, attack=(top / SR - on) * 1000, end=tail[-1] / SR if len(tail) else 0, peak=20 * np.log10(pk + 1e-9), loud=loudness(x),
                centre=float((f * p).sum() / p.sum()), low=float(f[np.searchsorted(q, .05)]), high=float(f[min(len(f) - 1, np.searchsorted(q, .95))]),
                wide=float(side), clipped=int((np.abs(x) > 0.999).sum()), first=20 * np.log10(np.abs(x[:, :2]).max() + 1e-9), last=20 * np.log10(np.abs(x[:, -2:]).max() + 1e-9))

# ---- cutting ----------------------------------------------------------------------------------
def cut(x, a, b=None): return x[:, int(a * SR): None if b is None else int(b * SR)].copy()
def trim(x, floor=-46, pre=0.002, post=0.03):
    """off with the silence at both ends; the sound starts `pre` seconds in"""
    e = env(x); i = np.nonzero(e > e.max() * db(floor))[0]
    if not len(i): return x[:, :1]
    return x[:, max(0, i[0] - int(pre * SR)): i[-1] + int(post * SR)].copy()
def fade(x, head=0.001, tail=0.02):
    y = x.copy(); a, b = min(y.shape[1], max(1, int(head * SR))), min(y.shape[1], max(1, int(tail * SR)))
    y[:, :a] *= np.linspace(0, 1, a); y[:, -b:] *= np.cos(np.linspace(0, np.pi / 2, b)) ** 2; return y
def short(x, length, tail=None):
    """no longer than this, dying away over the last part"""
    n = int(length * SR); return fade(x[:, :n], tail=tail or length * 0.4) if x.shape[1] > n else x
def decay(x, half):
    """hurry the tail along: another 6 dB down every `half` seconds after the loudest moment"""
    t = (np.arange(x.shape[1]) - np.argmax(env(x))) / SR; return x * 0.5 ** (np.maximum(t, 0) / half)
def mono(x): m = x.mean(0); return np.stack([m, m])
def level(x, to=-20.0): return x * db(to - loudness(x))
def tidy(x, floor=-46, tail=0.02):
    """trimmed, faded, no rumble, no DC, peak at -1 dBFS: how everything leaves the room (the game sets its real level)"""
    y = fade(trim(eq(x, lows=30), floor), tail=tail); return y * (0.89 / max(peak(y), 1e-9))

# ---- shaping ----------------------------------------------------------------------------------
def varispeed(x, semis):
    """tape speed: pitch and length together. The natural choice for hits, creatures and cartoons."""
    r = 2 ** (semis / 12); n = int(x.shape[1] / r); t = np.arange(n) * r
    y = signal.sosfiltfilt(signal.butter(8, min(0.98, 0.95 / r), output="sos"), x) if r > 1 and x.shape[1] > 60 else x
    i = np.arange(x.shape[1])
    from scipy.interpolate import CubicSpline
    return np.stack([CubicSpline(i, c)(t) for c in y])
def ff(x, filt):
    r = subprocess.run(["ffmpeg", "-v", "error", "-f", "f32le", "-ac", "2", "-ar", str(SR), "-i", "-", "-af", filt, "-f", "f32le", "-ac", "2", "-ar", str(SR), "-"], input=x.T.astype("<f4").tobytes(), capture_output=True)
    if r.returncode: raise SystemExit(r.stderr.decode()[:400])
    return np.frombuffer(r.stdout, "<f4").reshape(-1, 2).T.astype(np.float64).copy()
def pitch(x, semis, formant=False, crisp=True):
    """pitch alone, the length stays (rubberband). For music, notes and voices."""
    return ff(x, f"rubberband=pitch={2 ** (semis / 12):.8f}:formant={'preserved' if formant else 'shifted'}:transients={'crisp' if crisp else 'smooth'}:pitchq=quality")
def tempo(x, ratio): return ff(x, f"rubberband=tempo={ratio:.8f}:pitchq=quality")
def eq(x, lows=None, highs=None, bell=()):
    """lows=high-pass Hz, highs=low-pass Hz, bell=[(Hz, dB, Q), ...]"""
    y = x
    if lows and y.shape[1] > 40: y = signal.sosfilt(signal.butter(2, lows, "high", fs=SR, output="sos"), y)
    if highs and y.shape[1] > 40: y = signal.sosfilt(signal.butter(4, highs, "low", fs=SR, output="sos"), y)
    for f, g, q in bell:
        A, w = 10 ** (g / 40), 2 * np.pi * f / SR; al = np.sin(w) / (2 * q)
        b, a = [1 + al * A, -2 * np.cos(w), 1 - al * A], [1 + al / A, -2 * np.cos(w), 1 - al / A]
        y = signal.lfilter(np.array(b) / a[0], np.array(a) / a[0], y)
    return y
def drive(x, amount): return np.tanh(x / max(peak(x), 1e-9) * db(amount)) / np.tanh(db(amount))
def mix(*parts):
    """(audio, seconds, dB) each, laid over one another; every part is brought to the same loudness first, so the dB is what you hear"""
    parts = [(level(x), t, d) for x, t, d in parts]; n = max(int(t * SR) + x.shape[1] for x, t, d in parts); y = np.zeros((2, n))
    for x, t, d in parts: i = int(t * SR); y[:, i:i + x.shape[1]] += x * db(d)
    return y
def loop(x, cross):
    """a seamless loop: the last `cross` seconds are folded back over the beginning, equal power"""
    n = int(cross * SR); k = x.shape[1] - n; w = np.linspace(0, np.pi / 2, n); y = x[:, :k].copy()
    y[:, :n] = y[:, :n] * np.sin(w) + x[:, k:] * np.cos(w); return y
def seam(x):
    """how much of a jolt the loop point is: spectral change across the join, next to the usual change inside (about 1 is inaudible, 2 is not)"""
    n = 2048; w = np.hanning(n); m = x.mean(0); z = np.concatenate([m[-n * 4:], m[:n * 4]]); S = lambda v, i: np.log(np.abs(np.fft.rfft(v[i:i + n] * w)) + 1e-4)
    j = np.abs(S(z, 4 * n - n) - S(z, 4 * n)).mean(); idx = np.linspace(0, len(m) - 2 * n - 1, 40).astype(int)
    return float(j / np.mean([np.abs(S(m, i) - S(m, i + n)).mean() for i in idx]))
def radio(x, lo=320, hi=3300, dirt=9, hiss=-46, seed=1):
    """down the line: a small speaker, a bit of dirt, a bed of hiss under the words only"""
    y = signal.sosfilt(signal.butter(4, [lo, hi], "band", fs=SR, output="sos"), mono(x)); y = drive(level(y, -20), dirt); y = signal.sosfilt(signal.butter(2, [lo, hi], "band", fs=SR, output="sos"), y)
    y = level(y, -20); n = np.random.default_rng(seed).normal(0, 1, y.shape[1]); n = signal.sosfilt(signal.butter(2, [600, 5200], "band", fs=SR, output="sos"), n); n = np.stack([n, n]); return y + level(n, -20 + hiss + 20)

# ---- the lane's own shelf ---------------------------------------------------------------------
class Lane:
    def __init__(self, name): self.name, self.rows = name, []
    def put(self, name, take, x, ids=(), why="", **more):
        """out/<name>_<take>.wav and a line in the ledger. more: root= (midi), loop=True, bpm=, beats=, bars=, first=, key=, text=, who=, ..."""
        f = facts(x); bad = []
        if f["clipped"] > 3: bad.append("CLIPPED")
        if not more.get("loop") and (f["first"] > -30 or f["last"] > -40): bad.append("STARTS OR ENDS WITH A CLICK")
        if not more.get("loop") and f["on"] > 12 and secs(x) < 3 and not more.get("slow"): bad.append(f"STARTS {f['on']:.0f} ms LATE")
        if more.get("loop"): more["seam"] = round(seam(x), 2)
        os.makedirs(OUT, exist_ok=True); save(x, os.path.join(OUT, f"{name}_{take}.wav"))
        self.rows.append(dict(name=name, take=take, secs=round(f["secs"], 3), loud=round(f["loud"], 1), ids=list(ids), why=why, **more))
        print(f"{name+'_'+str(take):18} {f['secs']:6.2f}s  on {f['on']:3.0f}ms attack {f['attack']:4.0f}ms  loud {f['loud']:6.1f} peak {f['peak']:5.1f}  {f['low']:5.0f}-{f['high']:5.0f} Hz centre {f['centre']:5.0f}  wide {f['wide']:.2f}" + (f"  seam {more['seam']}" if "seam" in more else "") + ("   !! " + ", ".join(bad) if bad else ""))
    def done(self):
        p = os.path.join(ROOT, "lanes", self.name + ".json"); json.dump(self.rows, open(p + ".tmp", "w"), indent=1); os.replace(p + ".tmp", p)
        names = {}
        for r in self.rows: names.setdefault(r["name"], []).append(r["take"])
        print(f"{len(self.rows)} recordings, {len(names)} names -> lanes/{self.name}.json"); gaps = [n for n, t in names.items() if sorted(t) != list(range(len(t)))]
        if gaps: print("!! takes must count 0,1,2,...:", gaps)
