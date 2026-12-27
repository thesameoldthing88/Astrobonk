"""sky.py: what the sky does twice a stage, the instruments of the band asked again, and crockery at last.
The bench (tune, held, struck, crowd ...) is band.py's, read up to its own shelf so that nothing of the band is cut here.
    sky.py                 all of it          sky.py umbra i_roll      only these; the rest of the ledger stays"""
import json, os, sys
H = os.path.dirname(os.path.abspath(__file__)); exec(open(os.path.join(H, "band.py")).read().split("# ---- the shelf")[0])
only = [a for a in sys.argv[1:]]; L = Lane("sky")
def want(n): return not only or n in only
R = np.random.default_rng
def ramp(t, d): u = np.clip(t / d, 0, 1); return u * u * (3 - 2 * u)
def T(x): return np.arange(x.shape[1]) / SR
def shape(x, f): return x * f(T(x))
def pan(x, p): return sit(x, p)
def rnd(x, secs_=.8, wet=.25, dark=3500, seed=5):
    """a room round it: a tail of soft noise, darker as it dies"""
    n = int(secs_ * SR); t = np.arange(n) / SR; q = R(seed).normal(0, 1, (2, n)) * 10 ** (-3 * t / secs_) * np.clip(t / .008, 0, 1); q = signal.sosfilt(signal.butter(2, [220, dark], "band", fs=SR, output="sos"), q); q /= np.sqrt((q ** 2).sum(1, keepdims=True))
    y = np.pad(x, ((0, 0), (0, n))); return y + wet * np.stack([np.pad(signal.fftconvolve(x[c], q[c]), (0, 1))[:y.shape[1]] for c in (0, 1)])
def lay(n, *parts):
    """(audio, seconds, dB, side): loudness-matched, on a table n seconds long"""
    y = np.zeros((2, int(n * SR)))
    for x, t, d, p in parts:
        z = pan(level(x), p) * db(d); i = int(t * SR); z = z[:, :max(0, y.shape[1] - i)]; y[:, i:i + z.shape[1]] += z
    return y
def full(x): return x * (.89 / peak(x))
def out(name, take, x, ids, why, **k): L.put(name, take, full(x if k.get("loop") else steep(x, 32)), ids=ids, why=why, **k)
def bend(x, ratio):
    """tape speed that changes on the way: ratio(seconds) is how fast the tape runs"""
    n = int(1.3 * SR); at = np.cumsum(ratio(np.arange(n) / SR)); at = at[at < x.shape[1] - 2]; j = np.arange(x.shape[1]); return np.stack([np.interp(at, j, c) for c in x])
# single held notes the sky's chords are laid from: (take, where it sounds)
SING = [("xQugWdtb5l1T8Rx9OIu3", 59.8), ("8lFZBYUd0tZTqX9UefP1", 66.75), ("ci8UxN78MYD8s0R4xAnI", 66.75)]
HUM = [("HS6pWCWRTARD9Ra9j30q", 60.05), ("FhOmHw2ZtDnbEdOccaBd", 66.75)]
BOWS = [("NnfL0NSsXoxBG3fx9AR8", 36.05), ("2Brn1NWzsp2XdMfIZymp", 48.05), ("Focuz6b0lm47nmrhGD6j", 60.05), ("guzM5eW6NRtH7fbR2Lkh", 71.95)]
USED = []
def note(shelf, to, a=1.6, n=4.2):
    """the nearest recorded note, brought to `to`, its even middle; the length stays and so does the mouth"""
    g, at = min(shelf, key=lambda q: abs(q[1] - to)); USED.append(g); x = cut(gen(g), .6, None); x = tune(x, at, to, keep=True, formant=True) if abs(to - at) > .3 else varispeed(x, to - at)
    x = steep(x, hz(to) * .7); x = even(x, .4, min(secs(x) - .4, a + n), .8); y = cut(x, .5, .5 + n); return fade(y, .05, .2)
GL = [("GCW6wPznVVAGi7IER63A", 99.3), ("OViCnekvxa2mGejZkTcy", 100.3)]; GK = [("eVFwzp4F2ouA3n7dSFKe", 102.2), ("OWIsNhF2tDcw0msX43QD", 103.16), ("9hSEAELOUOabrS1CYFnk", 104.1)]; BX = [("mGrAL0zt3pRcr9tnJJw2", 80), ("p6LRchGcbrYFpklMCEPj", 96)]
def ting(shelf, to, l=1.4, i=None):
    g, at = shelf[i] if i is not None else min(shelf, key=lambda q: abs(q[1] - to)); USED.append(g)
    return struck(tune(start(gen(g), -26), at, to, win=(.03, .5), harm=1), to, l, tail=l * .7, after=.06, side=.2)
def ids(*more): s = sorted(set(USED) | set(more)); USED.clear(); return s
RIM = "WOlgImDZtQWBSkqaJDTR"                                                     # a wet finger on the rim of a wine glass, 82.1
def rim(to, n):
    USED.append(RIM); x = varispeed(cut(gen(RIM), 1.0), to - 82.1); return x if secs(x) >= n else np.concatenate([x] * (int(n / secs(x)) + 1), 1)[:, :int(n * SR)]

# ================================ THE SKY =======================================================
if want("starfall"):
    # a second of glass sliding down through air, cut off by the ground: 1.05 s, and the last 30 ms are the cut
    for i, (top, side, second) in enumerate(((2320, -.2, 1.506), (2080, .2, 1.506), (2700, 0, .749))):
        f = lambda t: top * (1 - .74 * (np.clip(t / 1.05, 0, 1) ** 1.6)); r = gen(RIM); r = np.concatenate([cut(r, 1.0, secs(r) - .3)] * 2, 1); base = hz(82.1); loud = lambda t: ramp(t, .30) * (.25 + .75 * t / 1.05)
        a = bend(r, lambda t: f(t) / base); a2 = bend(r[:, 9000:], lambda t: f(t) / base * 1.004); b = bend(r, lambda t: f(t) / base * second); s = gen("dsR3eK9qoUfzx9h9EafL"); air = eq(bend(cut(s, 1 + i, 8 + i), lambda t: 1.0 - .72 * np.clip(t / 1.05, 0, 1)), highs=5200)
        gust = eq(gen("1W7iMB4AkoIjZXME8gcm"), lows=200); gust = gust[:, max(0, int((onset(gust, -12) - .75) * SR)):]
        x = lay(1.05, (shape(a, loud), 0, 0, side), (shape(a2, loud), 0, -6, -side), (shape(b, loud), 0, -11, -side), (eq(shape(air, loud), lows=400), 0, -12, -side), (gust, 0, -11, side)); out("starfall", i, fade(x, .01, .03), [RIM, "dsR3eK9qoUfzx9h9EafL", "1W7iMB4AkoIjZXME8gcm"], "glass sliding down through air, cut off by the ground", slow=True)
if want("starhit"):
    for i, (g, at, j, ja) in enumerate((("uSaIOgq4jrAzx3NWtDpO", None, "mEf4i7eOVccgJdfvre7a", -3), ("HkuBW0Cc7AW9WyS9vf0Q", None, "mEf4i7eOVccgJdfvre7a", 0))):
        x = gen(g); k = int(np.argmax(env(eq(x, highs=200), 12))) / SR; low = fade(cut(x, max(0, k - .03), k + 1.0), .004, .6); low = eq(low, bell=((140, 4, .8),)); jin = varispeed(gen(j), ja); jin = fade(start(eq(jin, lows=900), -16)[:, :int(1.5 * SR)], .001, 1.0)
        bells = [(ting(GL if n > 88 else BX, n, 1.3), t, -9 - 1.2 * m, (-.5, .5)[m % 2]) for m, (n, t) in enumerate(zip((81, 86, 93, 98, 100, 105), (0, .015, .09, .17, .27, .38)))]
        low = start(low, -14); out("starhit", i, fade(lay(1.9, (low, 0, 0, 0), (jin, .012, -7, .1), *bells), .001, .5), ids(g, j), "a soft round thump with a drawer of glass in it")
if want("umbra"):
    # breath in until 1.70 s, dark, and one thin glass note going round; the picture goes dark at exactly 1.70 (eclipse.rs: FALLS - LOOK_UP)
    D = 1.70; up = lambda t: np.clip(t / D, 0, 1) ** 1.8 * (1 - ramp(t - D, .10)); g = "uwqCLjgEpwWg3EFCeHq4"; b = gen(g); e = env(b, 80); k = int(np.argmax(e)) / SR; b = cut(b, max(0, k - 1.5), k + .8); b = b / np.maximum(env(b, 300), env(b, 300).max() * .12); b = np.pad(b, ((0, 0), (0, int(.2 * SR)))); g2 = "8BR18JFUE6SouyWEgTrC"; c = gen(g2); k = int(np.argmax(env(c, 80))) / SR; c = cut(c, max(0, k - 1.5), k + .8); c = c / np.maximum(env(c, 300), env(c, 300).max() * .12)
    parts = [(shape(b, up), 0, 0, -.5), (shape(c, up), 0, 0, .5)] + [(shape(note(HUM if n > 55 else BOWS, n, n=1.95), up), 0, -4, p) for n, p in ((50, 0), (57, -.4), (64, .4), (69, 0))]
    s = start(gen("hkPWBDzHxVUrvv0UNiSq"), -14); s2 = start(gen("g3mwg6tn8YcYgDNti6T5"), -14); USED.extend(("hkPWBDzHxVUrvv0UNiSq", "g3mwg6tn8YcYgDNti6T5", "oKIvmP2BfY3mRPnMZ998")); low = lambda t: np.exp(-t / 1.3) * (1 - ramp(t - 2.2, 1))
    parts += [(shape(eq(s, bell=((110, 5, .8),)), low), D, 2, 0), (shape(varispeed(s2, 5), low), D, -4, 0), (struck(tune(start(gen("oKIvmP2BfY3mRPnMZ998"), -26), 40.93, 38, win=(.03, .5), harm=1), 38, 2.4, tail=1.6, after=.15), D, -4, 0)]
    for i, (n, d, p) in enumerate(((81, -12, -.5), (88, -19, .5), (93, -17, 0))): parts.append((shape(rim(n, 6.3), lambda t: ramp(t, 1.3) * (1 - ramp(t - 3.0, 3.1)) * (.62 + .38 * np.sin(2 * np.pi * t * (.31 + .09 * i)))), D + .35, d, p))
    out("umbra", 0, fade(rnd(lay(8.0, *parts), 1.6, .10)[:, :int(8.4 * SR)], .02, .8), ids(g, g2), "a crowd breathes in, something enormous sits down, and one glass note goes round", slow=True, hit_at=D)
if want("diamond"):
    tide = lambda t: ramp(t, 1.5) ** 1.4 * (1 - ramp(t - 2.2, 2.2)); g = "8laMpAE5bewzik1fYiqQ"; ch = cut(gen(g), .5, 5.2); ch = varispeed(ch, 0); ch = even(ch, .1, min(4.2, secs(ch) - .2), .7)
    parts = [(ting(GL, n, 1.6), at, d, p) for at, n, d, p in ((0, 98, -1, 0), (.02, 105, -8, .4), (.11, 110, -13, -.4))] + [(ting(GK, n, 1.8), at, d, p) for at, n, d, p in ((0, 98, -5, 0), (.02, 105, -11, -.4))]
    parts += [(shape(ch, tide), .30, -2, 0)] + [(shape(note(SING, n), tide), .30, -9 - (n < 60) * 2, p) for n, p in ((57, -.4), (62, .4), (66, -.2), (69, .3), (74, 0))] + [(shape(note(BOWS, 38), tide), .30, -8, 0)]
    c = "fju8EBGHAip4JNk6Cyb7"; y = steep(gen(c), 250); k = int(np.argmax(env(y, 60))) / SR; parts.append((fade(cut(y, max(0, k - 1.2), k + 2), .2, 1.6), 1.62 - min(1.2, k), -9, 0))
    parts += [(ting(BX, n, 2.0), at, -2, p) for at, n, p in ((1.05, 81, -.2), (1.62, 86, .2))]
    out("diamond", 0, fade(rnd(lay(4.6, *parts), 1.4, .14)[:, :int(5.2 * SR)], .001, .9), ids(g, c), "the bead of sun, and everybody breathes out")
if want("unfold"):
    r = R(6400); caps = ("Clg4IWJ4X0ahPhMSoita", "KBF7PfQAqXHSkuckNNiC", "hbIsRuqqLOgSD1SsjJPI", "pyXQ4DlrxN168RIAuj86", "TMnJgE7IKXM2fXsTrkmu"); parts = []; glow = lambda t: ramp(t, 1.5) * (1 - ramp(t - 1.7, 1.6))
    for i, far in enumerate(np.linspace(0, 1, 12)):
        g = caps[i % len(caps)]; USED.append(g); x = start(eq(varispeed(gen(g), -9 + 7 * r.random() + 3 * far), lows=70, highs=3800 - 2300 * far), -20); parts.append((fade(x[:, :int(.4 * SR)], .004, .25), .10 + 1.5 * far ** .8 + .06 * r.random(), -1 - 12 * far, r.uniform(-.85, .85)))
    parts += [(shape(note(SING if n > 60 else HUM if n > 54 else BOWS, n, n=3.4), glow), .15, d, p) for n, p, d in ((43, 0, -7), (50, -.5, -8), (58, .5, -8), (61, 0, -10), (69, .3, -9))]
    parts += [(ting(BX if n < 92 else GK, n, 1.0), 1.1 + .17 * i + .06 * r.random(), -19 - 2 * r.random(), r.uniform(-.9, .9)) for i, n in enumerate((86, 93, 91, 98, 86, 103, 93, 98))]
    out("unfold", 0, fade(rnd(lay(3.4, *parts), 1.0, .2)[:, :int(3.8 * SR)], .001, .6), ids(), "umbrellas of wet rubber open one after another, further and further away, and a little light comes out", slow=True)
if want("let_go"):
    fall = lambda t: ramp(t, .16) * (1 - ramp(t - .30, 2.6)) ** 1.5; g, g2 = "4pWqwf1rqwkUwI0nEIsE", "lTBOCyBjfje04Kv3GGGX"; parts = []
    for q, p in ((g, -.4), (g2, .4)):
        x = gen(q); x = start(x, -14); parts.append((shape(x, lambda t: ramp(t, .10) * (1 - ramp(t - .4, 2.2))), 0, -3, p))
    parts += [(shape(note(SING if n > 54 else BOWS, n, n=3.0), fall), 0, d, p) for n, p, d in ((43, 0, -2), (50, -.5, -2), (58, .5, -1), (62, 0, 0), (69, .3, -2))]
    r = R(6450); scale = (74, 79, 82, 86, 91, 93, 98, 103)
    for i in range(15): u = i / 14; n = scale[min(7, i * 8 // 15 + int(r.random() < .5))]; parts.append((ting(BX if n < 92 else GK, n, 1.4), .12 + 1.5 * u + 1.2 * u * u + .04 * r.random(), -6 - 11 * u, r.uniform(-.9, .9)))
    out("let_go", 0, fade(rnd(lay(4.2, *parts), 1.3, .16)[:, :int(4.6 * SR)], .001, .9), ids(g, g2), "something as big as a hill lets its breath go, and the sour note is put right", slow=True)
if want("one_finger"):
    # C minor, the world it happens on (the dark side); one note short of home. Learned for this: a little late, never quite even
    G = "ZLVRoTJqCWCkwTC3OEGK"; src = gen(G); src = start(np.stack([src[0], src[0]]), -26); r = R(17); parts = []; flat = {76: 75, 69: 68, 64: 63}; made = {}
    for b, n in ((0, 67), (1, 76), (2, 74), (3, 72), (4, 74), (5, 72), (6, 69), (7, 67), (8, 64), (12, 67), (13, 76), (14, 74), (15, 72), (16, 72), (17, 71), (18, 72), (19, 74)):
        n = flat.get(n, n); l = 4.0 if b == 19 else 1.9
        if n not in made: made[n] = tune(src, 67.11, n, keep=n > 70, harm=2, win=(.05, .8))
        x = level(made[n], -20)[:, :int(l * SR)]; x = fade(x, .001, .5 if b != 19 else 2.4); v = 1.0 if b % 3 == 1 else .62 + .20 * r.random(); parts.append((x, b * .5 + .045 * r.random() + (.02 if b % 3 == 1 else 0), 20 * np.log10(v), 0))
    y = np.zeros((2, int(13.7 * SR)))
    for x, t, d, _ in parts: i = int(t * SR); x = x[:, :y.shape[1] - i]; y[:, i:i + x.shape[1]] += x * db(d)
    y = drive(full(eq(eq(rnd(y, .5, .15)[:, :y.shape[1]], lows=330), lows=330)), 4); y = eq(y, highs=2700); t = T(y); y = y * (.9 + .2 * np.sin(2 * np.pi * .13 * t + 1) * np.sin(2 * np.pi * .31 * t)); nz = eq(gen("dsR3eK9qoUfzx9h9EafL"), lows=400, highs=2600); nz = np.concatenate([nz, nz[:, ::-1]], 1)[:, :y.shape[1]]
    out("one_finger", 0, fade(level(y) + level(nz, -47), .02, 1.2), [G, "dsR3eK9qoUfzx9h9EafL"], "the lullaby on one finger, on an old upright at the other end of a long line; it stops one note short", slow=True, key=0, minor=True)
def lap(x, s, n, side):
    """a sound laid on a loop: what runs over the end comes in at the beginning"""
    x = pan(x, side); i = (int(s * SR) + np.arange(x.shape[1])) % n; y = np.zeros((2, n)); np.add.at(y[0], i, x[0]); np.add.at(y[1], i, x[1]); return y
if want("hold_devil"):
    S = 5.0; n = int(S * SR); turns = 8 / S; g = ("YzYtYjWhGJwrXq31bhII", "DoJaRRyUg8eplCpdHkOj"); d = "aNfKMucUfPvQfcZ3yovA"; y = np.zeros((2, n)); t = np.arange(n) / SR
    for i, k in enumerate(g):
        w = loop(cut(gen(k), 2.0 + i, 8.0 + i + .0)[:, :n + int(.9 * SR)], .9); w = level(even(w, .05, S - .05, .8, 300)); near = .5 + .5 * np.sin(2 * np.pi * (t * turns + i / 2)); hi = level(eq(np.tile(w, 2), lows=900)[:, n:]); lo = level(eq(np.tile(w, 2), highs=900)[:, n:]); z = (lo * (.4 + .6 * near) + hi * db(-3) * near ** 2); y += pan(z, (-.6, .6)[i] ) * 1.0
    y = level(y); c = eq(gen(d), lows=500, highs=8000); r = R(6); e = env(c, 8); pk, _ = signal.find_peaks(e, height=e.max() * .22, distance=int(.16 * SR)); pk = pk[pk < c.shape[1] - int(.5 * SR)]
    for j in range(17): k = pk[(j * 7) % len(pk)]; q = fade(c[:, max(0, k - int(.02 * SR)):k + int(.30 * SR)], .004, .2); s = S * (j + .5 * r.random()) / 17; y += lap(level(varispeed(q, -5 - 3 * r.random())), s, n, .8 * np.sin(2 * np.pi * s * turns)) * db(-11 - 5 * r.random())
    out("hold_devil", 0, y, [*g, d], "wind that turns on the spot with a kitchen in it", loop=True)
if want("hold_snow"):
    # the set itself (the band a small speaker has), hiss under it, and the crackle and the hum of the tube
    g, h = "In16NhKuBIYuoiOmRFvJ", "dsR3eK9qoUfzx9h9EafL"; S = 8.0; a = level(loop(cut(gen(g), 1.0, 1.0 + S + 1.2), 1.2)); b = level(loop(cut(gen(h), 1.0, 1.0 + S + 1.2), 1.2)); n = a.shape[1]; r = R(70); t = np.arange(n) / SR
    room = lambda v: eq(np.tile(v, 2), lows=220, highs=5600, bell=((420, 3, 1.0), (1500, 2, .8)))[:, n:]; y = level(room(a)) + db(-12) * level(room(b)); hum = sum(np.sin(2 * np.pi * f * t) * v for f, v in ((100, 1), (200, .6), (300, .35))); y = level(y) * (1 + .12 * np.sin(2 * np.pi * t / S * 3) + .06 * np.sin(2 * np.pi * t / S * 7)) + db(-15) * level(np.stack([hum, hum]))
    hiss = eq(level(room(b)), lows=900)
    for k in range(14): s = int((.02 + .95 * r.random()) * n); m = int((.004 + .012 * r.random()) * SR); i = (s + np.arange(m)) % n; y[:, i] += hiss[:, i] * db(3 + 6 * r.random()) * np.exp(-np.arange(m) / m * 4)
    out("hold_snow", 0, y, [g, h], "a television after the programmes, in the next room", loop=True)
if want("pot"):
    # the clay goes first and lowest, the plates settle on it
    for i, (a, b, s, d) in enumerate((("vBtolgizMXk56aGyfjzR", "RnF5bJ5oEUKOb3v0N6n5", -3, -4), ("AOucwl9OiNPMkyfnB4Xr", "CDcosCAjGrS1dKy4oXxQ", -2, -4), ("vBtolgizMXk56aGyfjzR", "CDcosCAjGrS1dKy4oXxQ", -5, -3), ("vBtolgizMXk56aGyfjzR", "RnF5bJ5oEUKOb3v0N6n5", -6, -6))):
        x = lay(.75, (start(varispeed(gen(a), s), -18), 0, 0, 0), (start(varispeed(gen(b), d), -18), .02, -5, .3)); out("pot", i, fade(eq(x, lows=110, bell=((420, 3, .8), (3800, -3, .8))), .001, .4), [a, b], "a clay pot goes, and the shards settle")

# ================================ THE BAND, ASKED AGAIN: choir, strings, cymbal ==========================================
SHELF = {}
def shelve(name, x, midi, ids, why, **more): SHELF.setdefault(name, []).append((x, midi, ids, why, more))
def hold(name, x, midi, ids, why, **k): y, ab, r = held(x, midi, **k); print(f"   {name} {midi}: loop {ab[0]:.2f}-{ab[1]:.2f} likeness {r:.2f}"); shelve(name, y, midi, ids, why, hold=ab)
SAME = dict(i_choir=-9.6, i_strings=-7.8, i_cymbal=-9.1)                 # as loud as the ones they replace, so no score has to be weighed again
def deliver():
    for name, rows in SHELF.items():
        for i, (x, midi, ids_, why, more) in enumerate(rows):
            y = level(x, SAME[name])
            for _ in range(3):
                if peak(y) > .97: y = .97 * np.tanh(y / .97 * 1.0) if peak(y) < 1.6 else y * (1.6 / peak(y)); y = level(y, SAME[name]) if peak(level(y, SAME[name])) < .99 else y
            L.put(name, i, y * min(1, .985 / peak(y)), ids=ids_, why=why, **({} if midi is None else dict(root=midi)), **more)
# the last few cents, off the finished notes (pitch followed twenty times a second)
TRIM = {("i_choir", 60): .05, ("i_strings", 36): -.045, ("i_strings", 48): -.04}
def solo(g, near, to, **k): return tune(gen(g), near, to, **k)
if want("i_cymbal"):
    g = "fju8EBGHAip4JNk6Cyb7"; x = start(steep(narrow(gen(g), .8), 180), -38); t = int(np.argmax(env(x, 60))) / SR; x = fade(x[:, :int((t + 2.4) * SR)], .03, 1.6); shelve("i_cymbal", x, None, [g], "a cymbal swell that ends in a soft crash", slow=True, hit_at=round(t, 3))
if want("i_choir"):
    for to, near, g, k in ((48, 59.8, "xQugWdtb5l1T8Rx9OIu3", dict(keep=True, formant=True)), (60, 59.8, "xQugWdtb5l1T8Rx9OIu3", {}), (67, 66.75, "8lFZBYUd0tZTqX9UefP1", {})):
        x = varispeed(solo(g, near, to, **k), TRIM.get(("i_choir", to), 0)); hold("i_choir", swell(steep(x, hz(to) * .75), -6, .4), to, [g], "a small choir on ah", least=2.0, most=3.2, cross=.5, atk=.07, low=.8, how=.7, trem=.3, tail=.45, side=.45)
if want("i_strings"):
    for to, near, g in ((36, 36.05, ("NnfL0NSsXoxBG3fx9AR8", "OP3epgWosccKfBqVz1qx")), (48, 48.05, ("2Brn1NWzsp2XdMfIZymp",)), (60, 60.05, ("Focuz6b0lm47nmrhGD6j", "3KdtkNxm94qQz2itIez8", "hk8r8C0e7kTVIVI8pHGX")), (72, 72, ("guzM5eW6NRtH7fbR2Lkh", "zsaW0v7KADZUdeYlPAj0", "AZPgFKjmqIebNpqLjYHQ"))):
        x = crowd(g, near, to, spread=(0, 5, -5), under=-3) if len(g) > 1 else (lambda v: together((v, 0, 0), (sit(varispeed(cut(v, .7), -.05), -.45), .02, -5), (sit(varispeed(cut(v, 1.3), .05), .45), .04, -6)))(solo(g[0], near, to, cents=4))
        hold("i_strings", swell(varispeed(x, TRIM.get(("i_strings", to), 0)), -7, .4), to, list(g), "a warm string section, one note", least=1.6, cross=.35, atk=.012, floor=-18, low=.8, how=.75, trem=.3, tail=.45)
deliver()
p = os.path.join(ROOT, "lanes", "sky.json")
if only and os.path.exists(p): old = json.load(open(p)); L.rows = [r for r in old if r["name"] not in {q["name"] for q in L.rows}] + L.rows
L.done()
