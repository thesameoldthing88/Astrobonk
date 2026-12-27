"""cut/mend.py: what an independent listener found wanting after the second session, asked for again and cut anew; and the yo-yo, which
nobody had recorded. gen/ -> out/ + lanes/mend.json. Run it LAST: what it delivers takes the place of rows in the other ledgers,
and a name with its take may stand in one ledger only."""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from voices import *                                               # the kit, and Dot's room
import voices2
def near(x, t, look=.04, pre=.0015):
    """from the start of the hit that lies near t"""
    i = int(max(0, t - look) * SR); s = x[:, i:int((t + look) * SR)]; e = env(s, 1.0); k = np.nonzero(e > e.max() * .12)[0][0]; return x[:, max(0, i + k - int(pre * SR)):].copy()
def lay(*parts):
    """(audio, seconds, dB of its own peak, side)"""
    n = max(int(t * SR) + x.shape[1] for x, t, *_ in parts); y = np.zeros((2, n))
    for x, t, d, *s in parts:
        a = ((s[0] if s else 0) + 1) * np.pi / 4; i = int(t * SR); z = x if not s else np.stack([x.mean(0) * np.cos(a), x.mean(0) * np.sin(a)]) * 1.414; y[:, i:i + x.shape[1]] += z / max(peak(z), 1e-9) * db(d)
    return y
def place(x, side):
    m = x.mean(0); return np.stack([m * np.cos((side + 1) * np.pi / 4), m * np.sin((side + 1) * np.pi / 4)]) * 1.4
def even(x, over=.5):
    """a loop with one level all the way round"""
    n = x.shape[1]; e = env(np.tile(x, 3), over * 1000)[n:2 * n]; return x * (np.median(e) / np.maximum(e, 1e-9))
def full(x): return x * (.8 / peak(x))
L = Lane("mend")

# ---- the yo-yo: string off an axle, a knock on a shin at 62 ms, string again --------------------
BLOCK = [("TCp5KNgzViWmzM4pj4yf", .91), ("g3JeccGoszzcAp51ayhQ", 1.98), ("nQEoWWoKMIEf5jTM1FNH", 3.77)]; BOX = [("a8xNaQQGzJWOsuX4loIO", .06), ("wiE5M2bJej0YYp7eGhMb", .18), ("cy5rZsD8gczSEeMPNLug", 0)]
ZA, ZB = "A62hTwfumxbm7DFeLqPL", "wwJmCbAES3sB1iaqjaST"
for i, (h, s, b, z, up, a, back, e) in enumerate([(1, 0, 1, ZA, 4, (0, .09), 4, (.43, .57)), (1, -1, 0, ZB, 4, (.05, .15), 5, (.45, .67)), (0, 2, 0, ZA, 3, (0, .09), 5.5, (.43, .59)), (2, 1, 2, ZB, 4, (.30, .40), 4, (.44, .66))]):
    (g, t), (k, u) = BLOCK[h], BOX[b]
    wood = mix((short(varispeed(near(eq(gen(g), lows=120), t), s), .10, .07), 0, -3), (short(varispeed(near(eq(gen(k), lows=80), u), 2), .13, .09), .001, 0))
    L.put("yoyo", i, tidy(lay((fade(varispeed(cut(gen(z), *a), up), .02, .02), 0, -9, -.15), (wood, .062, 0), (fade(varispeed(cut(gen(z), *e), back), .02, .07), .095, -8, .15)), tail=.03), ids=[g, k, z], why="zip, tock, zip: the string is a zipper, the knock is a hit's")

# ---- single effects ------------------------------------------------------------------------------
for i, (g, s, n, on) in enumerate([("RJchhps2ZVpyQIiHuExL", -1.5, .5, -9), ("uLHsXxPRmT4dQ8VX5vZz", 1, .26, -14)]):
    o, h = "TDBrGjD8ZsXzrJWBZfRo", "dsR3eK9qoUfzx9h9EafL"; T = np.arange(int(.9 * SR)) / SR; hook = short(varispeed(eq(gen(g), lows=150), s), n, n * .6); clack = short(cut(eq(gen(o), lows=120), .13), .16, .06)
    air = cut(eq(gen(h), lows=450, highs=2800), 3, 5)[:, :len(T)]; line = fade(level(air) + db(on) * level(np.stack([np.sin(2 * np.pi * 425 * T)] * 2)), .05, .45)
    L.put("pick_up", i, tidy(lay((hook, 0, 0), (clack, .004, -5), (line, .20, -17)), tail=.25), ids=[g, o, h], why="off the hook, and a line with nobody on it: its tone is 425 Hz")
x = varispeed(cut(eq(gen("UfrgOLpc7kdTwTta4S3L"), lows=400), .003, .88), -4); L.put("shush", 2, tidy(eq(fade(x, .02, .35), highs=8500, bell=[(3600, -5, 1.0)]), tail=.2), ids=["UfrgOLpc7kdTwTta4S3L"], why="a librarian")
x = cut(gen("Iu5oz4i3IAOB1HkmyZJl"), .25, 1.05); n = x.shape[1]; x = eq(x, lows=130) * db(np.interp(np.arange(n) / n, [0, .6, .75, 1], [11, 11, 0, 0])); L.put("choke", 1, tidy(fade(varispeed(x, -2), .003, .12), tail=.1), ids=["Iu5oz4i3IAOB1HkmyZJl"], why="it breathes in, and there is a sock")
# two rings with a gap one can hear between them: the first is stopped by a hand on the bell
x = eq(gen("rXsx4448dt4XYTjR9YeV"), lows=250); a = near(x, .37, .03); s, e = cut(a, 0, .39), cut(a, 1.22, 1.91); k = int(.02 * SR); w = np.linspace(0, np.pi / 2, k); ring = np.concatenate([s[:, :-k], s[:, -k:] * np.cos(w) + e[:, :k] * np.sin(w), e[:, k:]], 1)
one = cut(ring, 0, .49); T = np.arange(one.shape[1]) / SR; one = one * db(-26 * np.clip((T - .33) / .15, 0, 1)); y = np.zeros((2, int(1.6 * SR))); y[:, :one.shape[1]] += fade(one, .0005, .01); i = int(.5 * SR); b = fade(ring, .0005, .2)[:, :y.shape[1] - i]; y[:, i:i + b.shape[1]] += b
L.put("phone_ring", 0, tidy(y, tail=.3), ids=["rXsx4448dt4XYTjR9YeV"], why="two rings, the second at 0.50 s, and quiet before it")

# ---- two loops ------------------------------------------------------------------------------------
def snow():
    """a set that is on after the programmes: snow, its crackle, and the buzz of the tube"""
    S = 8.0; x = level(even(loop(cut(gen("yXfYGp7YSIkWrSFO0ONm"), 1, 2 + S), 1.0))); n = x.shape[1]; x = eq(np.tile(x, 2), lows=350, highs=9500, bell=((1800, 3, .7),))[:, n:]; t = np.arange(n) / SR; r = np.random.default_rng(71)
    y = x * (1 + .10 * np.sin(2 * np.pi * t * 2 / S)) + db(-13) * level(eq(np.tile(np.stack([2 * ((t * 100) % 1) - 1] * 2), 2), lows=300, highs=2600)[:, n:], loudness(x))
    for _ in range(26): s = int((.02 + .94 * r.random()) * n); m = int((.003 + .006 * r.random()) * SR); i = (s + np.arange(m)) % n; y[:, i] += x[:, i] * db(6 + 4 * r.random()) * np.exp(-np.arange(m) / m * 4)
    return y
def devil():
    """one wind that turns five times in six seconds, sand in it, and two things out of a kitchen. Seventeen cups made a clockwork of it"""
    S = 6.0; n = int(S * SR); t = np.arange(n) / SR; y = np.zeros((2, n))
    for i, k in enumerate(("YzYtYjWhGJwrXq31bhII", "DoJaRRyUg8eplCpdHkOj")):
        w = level(even(loop(cut(gen(k), 2 + i, 3 + i + S), 1.0)[:, :n])); hi = level(eq(np.tile(w, 2), lows=700)[:, n:]); lo = level(eq(np.tile(w, 2), highs=700)[:, n:]); turn = .5 + .5 * np.sin(2 * np.pi * (t * 5 / S + i / 2)); y += place(lo * (.45 + .55 * turn) + hi * db(-2) * turn ** 1.5, (-.6, .6)[i])
    y = level(y) + db(-11) * level(even(loop(cut(eq(gen("ScW1Mqwx5Q8OEiuUo8oH"), lows=1500), .3, 1.1 + S), .8)[:, :n])); r = np.random.default_rng(9); q = eq(gen("IrnEjECQx7oPylRs3Yiv"), lows=700, highs=8000)
    for s, k, up in ((.8, 6.36, -3), (3.3, 7.62, 1)): z = level(fade(varispeed(short(near(q, k, .06), .4, .25), up), .002, .1)); y[:, (int(s * SR) + np.arange(z.shape[1])) % n] += place(z, .7 * np.sin(s * 5)) * db(-9 - 3 * r.random())
    return y
L.put("hold_snow", 0, full(snow()), ids=["yXfYGp7YSIkWrSFO0ONm"], why="a television after the programmes", loop=True)
L.put("hold_devil", 0, full(devil()), ids=["YzYtYjWhGJwrXq31bhII", "DoJaRRyUg8eplCpdHkOj", "ScW1Mqwx5Q8OEiuUo8oH", "IrnEjECQx7oPylRs3Yiv"], why="wind that turns on the spot with a teacup in it", loop=True)

# ---- five lines ------------------------------------------------------------------------------------
S1, S2 = "3ySaOeq5IGmr3kGaIu2H", "VqzRjndcdfg8z8TxSutC"; WORDS = voices2.scripts()
for lid, g, a, b, most in (("hollow_nobody", S2, 8.28, 13.5, 1.0), ("hollow_front", S1, 30.3, 36.8, .75), ("node_1", S2, 14.55, 18.6, .75), ("hiccups_1", S1, 19.65, 22.85, .75), ("dog_1", S1, 23.5, 29.25, .75)):
    x = pauses(clean(g, a, b), most); l = WORDS[lid]; save(finish(x), os.path.join(OUT, "clean", lid + ".wav")); L.put("v_" + lid, 0, dot(x), ids=[g], why=l["how"], text=l["text"], who=l["who"])
L.done(); mine = {(r["name"], r["take"]) for r in L.rows}
for lane in ("bodies", "sky", "voices2"):
    p = os.path.join(ROOT, "lanes", lane + ".json"); rows = json.load(open(p)); left = [r for r in rows if (r["name"], r["take"]) not in mine]
    if len(left) < len(rows): json.dump(left, open(p + ".tmp", "w"), indent=1); os.replace(p + ".tmp", p); print(len(rows) - len(left), f"rows left lanes/{lane}.json")
