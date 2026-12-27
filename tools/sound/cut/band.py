"""band.py: the instruments of the score engine, cut from single notes. Works here and in the listening booth's sandbox.
A held note's loop is baked in: whatever follows hold[1] is what follows hold[0], so the jump back is already seamless."""
import json, os, sys
H = os.path.dirname(os.path.abspath(__file__)); sys.path.insert(0, os.path.dirname(H))
from kit import *
from kit import signal
hz = lambda m: 440 * 2 ** ((m - 69) / 12)

# ---- pitch, to the cent ----------------------------------------------------------------------
def fine(x, near, a=None, b=None, harm=4, wide=0.7):
    """the average pitch between a and b seconds: centre of gravity of each harmonic's peak, near the pitch we expect"""
    m = x.mean(0)[int((a or 0) * SR): None if b is None else int(b * SR)]; n = 1 << 19
    P = np.abs(np.fft.rfft(m * np.hanning(len(m)), n)) ** 2; df = SR / n; tot = w = 0
    for h in range(1, harm + 1):
        f = hz(near) * h
        if f > 9000: break
        l, r = int(f * 2 ** (-wide / 12) / df), int(f * 2 ** (wide / 12) / df) + 1; k = l + int(np.argmax(P[l:r])); l = max(0, int(k * 2 ** (-.45 / 12))); r = int(k * 2 ** (.45 / 12)) + 1
        p = P[l:r]; p = np.where(p > p.max() * 1e-3, p, 0); c = (np.arange(l, r) * p).sum() / p.sum() * df / h; tot += np.log2(c) * p.sum() ** .5; w += p.sum() ** .5
    return 69 + 12 * (tot / w - np.log2(440))
def body(x):
    e = env(x, 30); i = np.nonzero(e > e.max() * db(-10))[0]; return i[0] / SR, i[-1] / SR
def tune(x, near, to, cents=0, keep=False, formant=False, harm=4, win=None):
    """bring a note that sounds near `near` to exactly `to`. keep: length and vibrato stay (rubberband), else tape speed"""
    f = (lambda v, s: pitch(v, s, formant=formant, crisp=False)) if keep else varispeed
    at = near
    for _ in range(3):
        a, b = win or body(x)
        if not win: a, b = a + .1 * (b - a), b - .1 * (b - a)
        d = to + cents / 100 - fine(x, at, a, b, harm)
        if abs(d) < .004: break
        x = f(x, d); at = to
        if win: win = tuple(t / 2 ** (d / 12) for t in win) if not keep else win
    return x
def steady(x, near, to, cents=0, slow=.35, hold=1.0, bloom=0, scoop=0):
    """a held solo note brought to `to` and kept there: slow drift is taken out by riding the tape speed, the vibrato stays"""
    import librosa
    m = x.mean(0); h = 512; p, v, c = librosa.pyin(m, fmin=hz(near - 1.8), fmax=hz(near + 1.8), sr=SR, frame_length=4096, hop_length=h, resolution=.05, max_transition_rate=8); q = librosa.hz_to_midi(p); e = env(x, 30)[::h][:len(q)]; q = q[:len(e)]
    ok = ~np.isnan(q) & (e > e.max() * db(-22)); i = np.arange(len(q)); q = np.interp(i, i[ok], q[ok]); k = np.hanning(max(3, int(slow * SR / h)) + 2); k /= k.sum(); r = len(k)
    s = signal.fftconvolve(np.pad(q, r, "reflect"), k, "same")[r:-r]; d = np.interp(np.arange(x.shape[1]), i * h, to + cents / 100 - s) * hold; T = np.arange(x.shape[1]) / SR - onset(x, -24); d = d - np.interp(np.arange(x.shape[1]), i * h, q - s) * np.clip((bloom - T) / max(bloom, .01) * 1.6, 0, 1) - scoop * np.exp(-np.maximum(T, 0) / .045); t = np.concatenate([[0], np.cumsum(2 ** (-d / 12))]); n = int(t[-1]); at = np.interp(np.arange(n), t, np.arange(len(t))); at = at[at < x.shape[1] - 1]
    from scipy.interpolate import CubicSpline
    up = max(0, d.max()); y = signal.sosfiltfilt(signal.butter(8, min(.98, .95 * 2 ** (-up / 12)), output="sos"), x) if up > .3 else x; j = np.arange(x.shape[1])
    return np.stack([CubicSpline(j, ch)(at) for ch in y])
def narrow(x, side=0.5):
    m, s = x.mean(0), (x[0] - x[1]) / 2 * side; return np.stack([m + s, m - s])
def steep(x, f): return signal.sosfiltfilt(signal.butter(3, f, "high", fs=SR, output="sos"), x)

# ---- struck and plucked ----------------------------------------------------------------------
def clean(x, after=0.12, keep=14, floor=-30, wide=2, top=16000):
    """past the attack only the note's own partials stay: hiss, ticks and rumble under a ringing tone go"""
    n, h = 4096, 512; w = np.hanning(n); P = np.pad(x, ((0, 0), (n, n))); T = np.arange(0, P.shape[1] - n, h)
    S = np.stack([np.fft.rfft(P[:, t:t + n] * w) for t in T], 1); on = onset(x, -20); t = (T + n / 2 - n) / SR - on
    A = np.abs(S).mean(0); sel = (t > .08) & (t < .6); L = 20 * np.log10(A[sel].mean(0) + 1e-9)
    pk, q = signal.find_peaks(L, prominence=9, height=L.max() - 55); pk = pk[np.argsort(-q["peak_heights"])][:keep]
    g = np.zeros(A.shape[1])
    for p in pk: g = np.maximum(g, np.clip(1.6 - np.abs(np.arange(len(g)) - p) / wide * .8, 0, 1))
    m = np.clip((t - after) / .12, 0, 1)[:, None]; G = (1 - m) + m * (db(floor) + (1 - db(floor)) * g); y = np.zeros_like(P); z = np.zeros(P.shape[1])
    for i, s in enumerate(T): y[:, s:s + n] += np.fft.irfft(S[:, i] * G[i], n) * w; z[s:s + n] += w ** 2
    return (y / np.maximum(z, 1e-3))[:, n:-n]
def start(x, floor=-26, pre=0.002):
    i = max(0, int((onset(x, floor) - pre) * SR)); return x[:, i:].copy()
def struck(x, f, length, tail=None, half=None, low=.7, scrub=True, after=.12, floor=-26, side=.5, **k):
    y = steep(narrow(x, side), max(28, hz(f) * low))
    y = start(y, floor)
    if scrub: y = clean(y, after, **k)
    if half: y = decay(y, half)
    y = y[:, :int(length * SR)]; return fade(y, .001, tail or length * .45)

# ---- held --------------------------------------------------------------------------------------
def even(x, a, b, how=.85, ms=160):
    """level the swell and sag of a long note between a and b, leave its vibrato alone"""
    e = env(x, ms); i, j = int(a * SR), int(b * SR); want = np.median(e[i:j]); g = (want / np.maximum(e, want * .2)) ** how
    g[:i] = g[i]; g[j:] = g[j]; k = int(.08 * SR); g = signal.fftconvolve(np.pad(g, k, "edge"), np.ones(k) / k, "same")[k:-k]; return x * g
def held(x, f, first=.45, least=1.0, most=2.4, cross=.14, low=.7, how=.85, side=.5, atk=.004, floor=-30, tail=.3, end=None, trem=.5):
    """-> (audio, [a, b]): attack, a stretch that goes round without a wobble, and a soft end"""
    x = start(steep(narrow(x, side), max(26, hz(f) * low)), floor); e = env(x, 40); big = np.median(e[int(.3 * SR): int(1.5 * SR)]); z = np.nonzero(e > big * .5)[0][-1] / SR - .06
    if end: z = min(z, end)
    x = even(x, first * .7, z, how); x = even(x, first * .7, z, trem, 55) if trem else x; x = x / env(x, 40)[int(first * SR):int(z * SR)].max() * .5
    c = int(cross * SR); m = x.mean(0); best = None; q = int(.004 * SR); L = lambda v: np.log(np.abs(np.fft.rfft(v * np.hanning(len(v))))[: len(v) // 3] + 1e-3)
    for a in np.arange(max(first, cross + .05), z - least - .02, .03):
        i = int(a * SR); T = m[i - c:i]; lo, hi = i + int(least * SR), min(int(z * SR), i + int(most * SR))
        if hi - lo < 100: continue
        R = m[lo - c:hi]; num = signal.fftconvolve(R, T[::-1], "valid"); den = np.sqrt(np.convolve(R ** 2, np.ones(c), "valid") * (T ** 2).sum()) if len(R) < 3000 else np.sqrt(np.maximum(np.concatenate([[0], np.cumsum(R ** 2)])[c:] - np.concatenate([[0], np.cumsum(R ** 2)])[:-c], 1e-12) * (T ** 2).sum())
        r = num[:len(den)] / den; k = int(np.argmax(r)); j = lo + k; sc = r[k] + .06 * (j - i) / SR / most
        if best is None or sc > best[0]: best = (sc, r[k], i, j)
    _, r, i, j = best; r = max(0, min(1, r)); w = np.linspace(0, np.pi / 2, c); p, s = np.cos(w) ** 1, np.sin(w); n = 1 / np.sqrt(p * p + s * s + 2 * r * p * s)
    y = x[:, :j].copy(); y[:, j - c:j] = (x[:, j - c:j] * p + x[:, i - c:i] * s) * n
    t = int(tail * SR); y = np.concatenate([y, x[:, i:i + t]], 1); y = fade(y, atk, tail * .95)
    return y, [round(i / SR, 5), round(j / SR, 5)], round(float(r), 3)
def sit(x, p):
    m = narrow(x, .4); a = (p + 1) * np.pi / 4; return np.stack([m[0] * np.cos(a), m[1] * np.sin(a)]) * 2 ** .5
def swell(x, d, t):
    """a bow or a breath takes a moment to speak"""
    x = start(x, -24); u = np.clip(np.arange(x.shape[1]) / SR / t, 0, 1); return x * db(d * (1 - np.sin(u * np.pi / 2)))
def crowd(g, n, to, spread=(0, 6, -6, 3), late=(0, .03, .05, .02), under=0, seat=.45, **k):
    """the same people more than once: each take a few cents and a few hundredths apart, as a section really is"""
    chairs = (0,) if len(g) == 1 else (-1, 1) if len(g) == 2 else (0, -1, 1, .3)
    return together(*[(sit(solo(i, n if not isinstance(n, tuple) else n[j], to, cents=spread[j % len(spread)], **k), chairs[j % 4] * seat), late[j % len(late)], under if j else 0) for j, i in enumerate(g)])
def together(*parts):
    """several players on one note: (audio, seconds late, dB)"""
    return mix(*[(start(x, -30), t, d) for x, t, d in parts])

def punch(x, dB, tau=.06, flat=0.0):
    """a tongue or a pick: louder at the front, by dB, settling within tau seconds. flat: first take out the swell that follows"""
    y = start(x, -24); t = np.arange(y.shape[1]) / SR
    if flat: e = env(y, 40); y = y * (np.median(e[int(.06 * SR):int(.25 * SR)]) / np.maximum(e, e.max() * .05)) ** (flat * np.clip((t - .03) / .05, 0, 1))
    return y * db(dB * np.exp(-t / tau))

# ---- the shelf ---------------------------------------------------------------------------------
L = Lane("band"); SHELF = {}
def shelve(name, x, midi, ids, why, **more): SHELF.setdefault(name, []).append((x, midi, ids, why, more))
def hold(name, x, midi, ids, why, **k):
    y, ab, r = held(x, midi, **k); print(f"   {name} {midi}: loop {ab[0]:.2f}-{ab[1]:.2f} likeness {r:.2f}"); shelve(name, y, midi, ids, why, hold=ab)
def deliver():
    """all the notes of an instrument leave equally loud, the loudest peak of the set at -1 dBFS"""
    for name, rows in SHELF.items():
        rows.sort(key=lambda r: r[1] if r[1] is not None else 0); same = [level(r[0], -20) for r in rows]; top = max(peak(s) for s in same)
        for i, ((x, midi, ids, why, more), s) in enumerate(zip(rows, same)): L.put(name, i, s * (.89 / top), ids=ids, why=why, **({} if midi is None else dict(root=midi)), **more)
    p = os.path.join(ROOT, "lanes", "band.json")
    if only and os.path.exists(p): order = [r["name"] for r in json.load(open(p))]; L.rows = [r for r in json.load(open(p)) if r["name"] not in SHELF] + L.rows; L.rows.sort(key=lambda r: (order.index(r["name"]) if r["name"] in order else 99, r["take"]))       # one instrument again: the others stay as they are
    L.done()
only = [a for a in sys.argv[1:] if a.startswith("i_")]
MOVED = ("i_cymbal", "i_choir", "i_strings")                 # recorded again in the second session: cut/sky.py delivers them now
def want(n): return n not in MOVED and (not only or n in only)

# ================================ THE BAND ======================================================
def solo(g, near, to, **k): return tune(gen(g), near, to, **k)
def pluck(g, near, to, **k): return tune(start(gen(g), -26), near, to, win=(.03, .5), **k)
if want("i_box"):
    for g, near, to, l in (("mGrAL0zt3pRcr9tnJJw2", 80, 72, 3.2), ("mGrAL0zt3pRcr9tnJJw2", 80, 79, 3), ("mGrAL0zt3pRcr9tnJJw2", 80, 85, 2.7), ("p6LRchGcbrYFpklMCEPj", 96, 92, 2.4)):
        x = pluck(g, near, to, harm=1); shelve("i_box", struck(x, to, l, tail=l * .6, after=.1, side=0, wide=3), to, [g], "one tine of a worn wooden music box")
if want("i_glass"):
    for g, near, to in (("GCW6wPznVVAGi7IER63A", 99.3, 86), ("CCin6Ug463gMwsBBPkG1", 99.3, 95), ("OViCnekvxa2mGejZkTcy", 100.3, 105)):
        x = struck(pluck(g, near, to, harm=1), to, .9, tail=.5, after=.05); t = "OViCnekvxa2mGejZkTcy"
        if to < 100: x = together((x, 0, 0), (fade(steep(start(pluck(t, 100.3, to + 12, harm=1)), 2500), .001, .25)[:, :int(.3 * SR)], 0, -9))
        shelve("i_glass", fade(x, .0005, .1), to, [g, t], "a small crystal glass, tapped")
if want("i_theremin"):
    for g, near, to in (("kyQ3TzWXVsQXpZRk0qWq", 71.9, 67), ("FS6vMbRVSdg3SZKNY9xL", 71.8, 74), ("NJ54nVZUjLudLy2nXNUm", 83.9, 82)):
        hold("i_theremin", steady(gen(g), near, to, cents=6 if to == 67 else 0, bloom=.5, scoop=.8), to, [g], "a theremin, one lonely note", least=1.2, atk=.02)
if want("i_whistle"):
    for to in (84, 89):
        g = "gNaLg5LaM7H8qv5rw7Yo"; hold("i_whistle", varispeed(steady(gen(g), 91, 91, bloom=.35, scoop=.3), to - 91), to, [g], "a man whistling to himself", least=1.0, atk=.015, side=.2)
if want("i_choir"):
    for to, n, g in ((48, 48.1, ("Bu1wweMHKhrd9hC7yCSo",)), (60, (60.5, 59.6), ("VdkaZW5KxpZPiFoCu7R7", "62hNFxZ9sA0l3R8TjmOr")), (67, 67.3, ("r0vsBGDhH0zZEBscaOsz",))):
        x = crowd(g, n, to) if to == 60 else solo(g[0], n, to)
        if to == 60: x = together((x, 0, 0), (sit(solo("r0vsBGDhH0zZEBscaOsz", 67.3, 60, cents=3, keep=True, formant=True), .15), .01, -2)); g += ("r0vsBGDhH0zZEBscaOsz",)
        hold("i_choir", swell(eq(x, bell=((3000, -3 if to == 60 else 0, .7),)), -6, .4), to, list(g), "a small choir on ah", least=2.0, most=3.2, cross=.5, atk=.07, low=.8, how=.7, trem=.3, tail=.45, side=.5 if to == 60 else 1.0)
if want("i_oo"):
    for to, n, g, k in ((48, (47.8, 47.6, 47.7), ("mTdJGxK8FkV815LJcVg9", "YoSjMOSOFGvMYprBDvYk", "YKJrTVBItuzWEKFlBR1Q"), {}), (60, 67.3, ("MnCUze5gqJoLgWFVS9pg",), dict(keep=True, formant=True)), (67, 67.3, ("MnCUze5gqJoLgWFVS9pg",), {})):
        x = crowd(g, n, to, spread=(0, 4, -4), under=-5, **k) if to < 60 else solo(g[0], n, to, **k)
        if to == 60: x = together((x, 0, 0), (sit(solo("gWcS1EImv6t3YOj5dWNj", 59.6, 60, cents=-3), -.4), .02, -4), (sit(solo("V8SsXgiIzGFDRETYIm46", 60.6, 60, cents=4), .4), .03, -5)); g += ("gWcS1EImv6t3YOj5dWNj", "V8SsXgiIzGFDRETYIm46")
        hold("i_oo", swell(x, -6, .45), to, list(g), "the same choir, oo, hushed", least=2.0, most=3.2, cross=.5, atk=.08, low=.8, how=.75, trem=.4, tail=.45, side=.5 if to < 67 else 1.0)
if want("i_strings"):
    for to, n, g in ((36, 36, ("FW4xM88i3pohBlrLsXOM", "E3a1iKvBZU44ZxUJ5xWa", "k1JbA2l3RxBpwit0ocR1")), (48, 47.8, ("Q2RTFIvFmcEsgCDR8Wnz",)), (60, 60, ("uvFQ3RVTLisSUGSLnT4d", "04MQAGc4kmDKcvYtJjra", "gryVNA8MpnHMydw6IiJC")), (72, 72.3, ("CX4u6gvmPdN1xVw4Xf7h", "VKiLNXOdAim3BA58P1oz", "syTFqCOie76GhMp3axi4"))):
        x = crowd(g, n, to, spread=(0, 5, -5), under=-3) if len(g) > 1 else (lambda v: together((sit(varispeed(v, .03), 0), 0, 0), (sit(varispeed(cut(v, .7), -.05), -.45), .02, -5), (sit(varispeed(cut(v, 1.3), .05), .45), .04, -6)))(solo(g[0], n, to))
        hold("i_strings", swell(eq(x, bell=((3200, -2, .7),)), -7, .4), to, list(g), "a warm string section, one note", least=1.6, cross=.35, atk=.012, floor=-18, low=.8, how=.75, trem=.3, tail=.45)
if want("i_brass"):
    for to, n, g in ((48, (47.7, 47.7), ("WBwOTjsH62i7QGrWQ4bg",)), (60, (60, 60, 60), ("ugllUbzgAEIcZH2bKgJp", "EWOUfuSRq6pDOnRExkfl", "uJDVS1npTYvrQHg8cLqr")), (72, (71.8, 71.9, 71.9), ("kqUjvYJIyikOCD5aWunH", "WLPDKQgyXxUO3ELfo6VJ", "eKWa8RV4xXZGNlVwcTqo"))):
        hold("i_brass", eq(crowd(g, n, to, late=(0, .008, .014, .01), spread=(0, 5, -5, 3) if len(g) > 1 else (0,) * 4), bell=((450, -3, .8), (1700, 2, .8), (4200, -4, .7))), to, list(g), "a proud brass section", least=1.2, cross=.25, atk=.012, how=.7, trem=.3)
if want("i_stab"):
    for gs, near, to in ((("6Wl4F9Hyifees3Ts5RoQ", "we6MQXrGTbcY1xvIIKuf"), 48.05, 48), (("lIbhmiNIoxqvJeTrImSB", "C6VPRfT1ukU7AebMi7CZ"), 59.9, 60)):
        x = together(*[(sit(pluck(g, near, to), (-.35, .35)[i]), .006 * i, 0) for i, g in enumerate(gs)]); x = punch(eq(x, bell=((420, -3, .8), (2600, 2, .8))), 4, .04, flat=.5); shelve("i_stab", struck(x, to, .42, tail=.25, scrub=False, floor=-12, side=.9), to, list(gs), "brass, short and cheeky")
    ps = ("kqUjvYJIyikOCD5aWunH", "WLPDKQgyXxUO3ELfo6VJ"); x = together(*[(sit(solo(g, 71.9, 72), (-.3, .3)[i]), .004 * i, 0) for i, g in enumerate(ps)]); x = struck(punch(x, 5, .05, flat=.6), 72, .38, tail=.24, scrub=False, floor=-12); shelve("i_stab", x, 72, list(ps), "trumpets, one bright bite")
if "i_tuba" in only:                                           # no score asks for a tuba: it is cut only when it is named, and is not in the bank
    for g, near, to in (("5UgH7Nwr4tbktItTy4gV", 39.1, 31), ("5UgH7Nwr4tbktItTy4gV", 39.1, 38), ("5UgH7Nwr4tbktItTy4gV", 39.1, 45)):
        x = punch(pluck(g, near, to), 5, .07, flat=.8); shelve("i_tuba", struck(eq(x, bell=((900, 4, .7),)), to, .62, tail=.4, scrub=False, floor=-14), to, [g], "a tuba saying poomp")
if want("i_kazoo"):
    for to in (60, 67):
        g = "MMtc7JH1nxEjjMO0Pcet" if to == 60 else "VgcTXriB9dkttcvD7Q71"; x = together((level(varispeed(steady(gen(g), 62.25, 62, slow=.25), to - 62), -20), 0, 0), (level(steep(varispeed(steady(gen("RmlRxzpsEnMlK4iXXkLK"), 60.31, 60, slow=.25), to - 60), 250), -20), 0, 0)); hold("i_kazoo", eq(x, bell=((3600, -3, .8),)), to, [g, "RmlRxzpsEnMlK4iXXkLK"], "one kazoo, total confidence", least=.9, how=.95, atk=.008)
if want("i_bell"):
    for to in (60, 67):
        g = "7862LLrJPAN0JAM0CW8A"; x = pluck(g, 73.05, to, harm=1); shelve("i_bell", struck(x, to - 12, 5, tail=3, after=.3, wide=2, keep=20, side=.4), to, [g], "a church bell; the strike note is the root, the hum an octave under it")
if want("i_timp"):
    for g, near, to in (("oKIvmP2BfY3mRPnMZ998", 40.93, 41), ("oKIvmP2BfY3mRPnMZ998", 40.93, 47)):
        x = pluck(g, near, to, harm=1); shelve("i_timp", struck(x, to, 1.7, tail=1, after=.15, side=.3), to, [g], "a kettledrum; the root is its principal tone")
if want("i_roll"):
    g = "uUT0dUwCDj50pQAGS9K3"; x = varispeed(start(steep(narrow(gen(g), .35), 45), -32), -4)[:, :int(2.7 * SR)]; x = eq(x, bell=((150, 7, .7), (2200, -10, .5))); shelve("i_roll", fade(x, .02, .34), None, [g], "a timpani roll that swells for two seconds and stops", slow=True)
if want("i_cymbal"):
    g = "6HRbhLwef6nkkSsQqDNL"; y = gen(g); y = np.stack([y[0], y[0] * .8 + .2 * y[1]]); x = start(steep(y, 180), -38); t = int(np.argmax(env(x, 60))) / SR; x = fade(x[:, :int((t + 2.4) * SR)], .03, 1.6); shelve("i_cymbal", x, None, [g], "a cymbal swell that ends in a soft crash", slow=True, hit_at=round(t, 3))
if want("i_glock"):
    for g, near, to in (("eVFwzp4F2ouA3n7dSFKe", 102.2, 91), ("OWIsNhF2tDcw0msX43QD", 103.16, 98), ("9hSEAELOUOabrS1CYFnk", 104.1, 105)):
        x = pluck(g, near, to, harm=1); shelve("i_glock", struck(x, to, 1.2, tail=.7, after=.06), to, [g], "a toy glockenspiel")
if "i_acc" in only:                                            # nor for an accordion
    for to, n, g in ((48, 48.2, ("5g4gXrDfmIP83OKyyoOy", "LZtBekajR16YqKOV8ZfQ")), (60, (60.2, 60.1), ("E5dyPu5TLstpq0M2VRo9", "f0TrvJlCB8qwF6BmnXfF")), (72, 72.1, ("J2QsnFKyBtJtYETPxaR0", "9b4qrIKcWHSUyvUh2XPb"))):
        hold("i_acc", eq(crowd(g, n, to, spread=(-1, 6), late=(0, .004), under=-8), bell=((3500, -4, .7),)), to, list(g), "an accordion with one button down, two reeds a breath apart", least=1.4, atk=.025, floor=-20, how=.7, trem=.3, cross=.25)
if want("i_pizz"):
    for g, near, to in (("IROBLdQYE2aSbmC5nZkW", 36.1, 36), ("kE3MzR7dWDv7lfUPgc5M", 48, 48), ("qTj1dMjffWiFXtQ7OGHB", 60, 60), ("kQ1DNkg0LvwOluZQOCBU", 72.5, 72)):
        x = pluck(g, near, to); shelve("i_pizz", struck(x, to, .8, tail=.45, after=.1), to, [g], "strings, plucked together")
if want("i_bass"):
    for g, near, to in (("lcjJkreoz9nvpv0yHlPB", 28.1, 28), ("CjcTgFOxGgVx4oWbCeNG", 36.05, 36), ("yK6rmXfKoe68MGBFmz8r", 45.2, 45)):
        x = pluck(g, near, to); shelve("i_bass", struck(x, to, 1.25, tail=.6, after=.1), to, [g], "an upright bass, plucked")
if want("i_twang"):
    for g, near, to in (("5e3iFNCpEpXSr7NGgxNA", 40, 40), ("tGyh9w3xhM7AuHdBqItq", 39.9, 46), ("TiMauwnM0JYo4tq6WCUW", 51.9, 52), ("mr81tgC5Zj0xAN2xf1lQ", 71, 64)):
        x = pluck(g, near, to); x = punch(eq(x, highs=9000, bell=((420, -2, .8), (1300, 4, .7), (2800, 6, .7))) if to < 50 else x, 3, .1); shelve("i_twang", struck(x, to, 3, tail=1.6, after=.15, keep=24, wide=3), to, [g], "a baritone guitar with tremolo, one lonesome note")
if want("i_wood"):
    for g, near, to in (("0fJeIOBF1P76VGDy9CLf", 77.8, 69), ("0fJeIOBF1P76VGDy9CLf", 77.8, 76), ("0fJeIOBF1P76VGDy9CLf", 77.8, 83)):
        x = tune(steep(gen(g), 300), near, to, harm=1, win=(.005, .15)); shelve("i_wood", struck(x, to, .16, tail=.12, scrub=False, low=.5, half=.035), to, [g], "a wood block")
if want("i_snare"):
    for g in ("qYCIJnBk2YMU4wXy0AfL", "N850Y2FgYjDQPLiVz9a1"): shelve("i_snare", fade(start(eq(steep(narrow(gen(g)), 160), bell=((420, -4, .9), (3000, 2, .7))), -26)[:, :int(.3 * SR)], .001, .2), None, [g], "a snare, brushed")
if want("i_kick"):
    for g, s in (("PKsTtRbBbMdCVqfaZ4Dn", 11), ("yzpZWbMp6uIwJlBWKMHU", 10)): shelve("i_kick", fade(start(steep(drive(steep(varispeed(narrow(gen(g), 0), s), 42), 9), 40), -26)[:, :int(.3 * SR)], .001, .2), None, [g], "a round soft kick")
deliver()
