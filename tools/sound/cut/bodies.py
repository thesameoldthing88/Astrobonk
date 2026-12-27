#!/usr/bin/env python3
"""cut/bodies.py: the BODIES lane: what was still made of arithmetic: bosses, neighbours, the door, the camp, the small planet. gen/ -> out/ + lanes/bodies.json.
   python cut/bodies.py              everything
   python cut/bodies.py tread nest   only these names (does not write the ledger)"""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from kit import *
# TAKES
T = {"trA1": "kiyYuTknk8ykz9QbDTJJ", "trA3": "BGhS9GbokGf8pC8diaNR", "trA4": "ItVkkak0djtzwmUQYwgd", "trB1": "3tAYCnwhIA9H2SoT1IRA", "trB2": "vXFDh6v0rSpVSN7WFXtt",
     "trB3": "If52Uhu5zap4vi0ykmuh", "coA1": "T5YamtRBbAzPSD8UFqTl", "coA2": "J4KayZlTtQKFARVaILbg", "coA3": "Srk2RsgbWl7klidFVXEq", "coA4": "NYzCyIrsRS5z5T60YVus",
     "phA2": "rXsx4448dt4XYTjR9YeV", "puA1": "t6SJLzz0ZUEcddYeSQBf", "puA2": "TDBrGjD8ZsXzrJWBZfRo", "aaA3": "rvSQ5aV6lt4XqZxAc6co", "baA1": "UY3Nn2WYx9HBJYdSmLDp",
     "baA2": "VOkMzZvZ9uHbEQROoyVo", "shA1": "W4PxzRJENb42ovjRy2Sg", "shA2": "qZAK20P8fnJdYHj7Uwt9", "shA3": "LWqKnStCE3hL3O5TcuZ6", "giA1": "k6wKRClc6FpH3jPCqcq6",
     "giA2": "X9vILOiILqhGzBuJFASd", "giA3": "CXs5LXfDof6WNYLg7JLZ", "suA2": "i1Wi41nkOdGit6qJSIAL", "dbA1": "vzTIC8XO1vGxuLdwGXDl", "dbB1": "1X6P5P0f8gqvz9grzbuD",
     "ajA2": "9qWelLvZm94LYebfznGn", "dsA4": "leCGJmUcjnM1xy1IgREh", "soA1": "M8meMBDx6KHjkJBKi9vS", "soA2": "g3JCo1yGKJiASdHvGn2I", "soA3": "8d4I0MJxD3AAMfcS4cRv",
     "neA1": "v4VGtL0dJ6iaxf94EEvO", "neA2": "PsWr7EIqMnIyP9ujugen", "neA3": "wUKJ34Hqb25Xk4CZfRvi", "neA4": "Nie7PNNYlxVTKgZxXRtv", "beA1": "yPyrhDO0P2xPLvoPrKxj",
     "beA3": "N0YEYzfMBabuGM3BXhPt", "beA4": "eRBlkt5IsR3CpqykiBSJ", "snA1": "nRBXFvpa96WWDA3lQH1w", "snA3": "jsPhg7BoxBHvUH6Kxtgg", "chA1": "mql8FX2PUmTfLp9zf5FJ",
     "chA4": "69vPH7jRFs4gRjdyEZUB", "gaA1": "lM6QBke4U8ymCpHenM4C", "gaA3": "4iHCRo66C6DZjNN6VubY", "gaA4": "1MgczCstF55IZaMRX0Qh", "laA1": "FFenVhy8Zwmax7pEpXOy",
     "plA1": "eeVp24wnIu5sJ6pHFvLK", "plA4": "ZvHH0yOGvqv19wnOKhaS", "flA2": "L3JxKPOV6U9FlpreBYlp", "flA3": "l3NSS1emp1bwjHGFtFIh", "flA4": "FwtruJTXN1fsunlJUV1D",
     "ckA2": "yvVdA7qwobh9vecS8VnP", "clA1": "TWiQyC31iaXpsxJ2rF9Q", "clA3": "dEQK5wCI8NfgMEz12plm", "wsA1": "1B0bHA1O3UigpaZBYWcQ", "wsA3": "pUh9LJWWzEs0UQ97vVOK",
     "bgA1": "EwYQTbRCwTJhZVphgi7q", "bgA3": "0aZ9CAHsNQIb9VXqL5kG", "bgA4": "0XgphHF0MJJKgSGhqDwr", "raA1": "hPfxXbzdfbeeaJRfVLci", "raA2": "eGIq3wY5rxXrFLKxv3mT",
     "raA3": "tqRaSNfdLge3cBK95Ksj", "raA4": "LVy6YEIFXz3HlGLcQail", "lbA2": "V6KtZsXMytXOrhnyfFMV", "rtA1": "9aywR1X8i1CUOp46176n", "rtA2": "wmfrzlwozooJA8OTNEcb",
     "rtA3": "vB421T9fQ62wW6ae1a62", "rtA4": "qUoWTvaJ9gOIQlk2qtpz", "woA1": "pUMpbG9hVofWlGbdF2Xs", "woA4": "Ec1iO7cRZljCv24KYlUH", "toA2": "fsLAI17Ainlhrvqv4NJY",
     "toA3": "cpVmFLaSnACIPPRWn37j", "toA4": "qFJcqtuND6OhUBUaHSg2", "soN1": "uiJemuiyRHdHetLd9z5i", "soF3": "8YeDEEPkbY8poqTVgmnt", "grA1": "OZsWYi646zPk52nflzcD",
     "grA3": "17VeZYnEzPCoPHOBP43A", "grA4": "84eljg25K7tUnVz0Pim4", "saA1": "9J79mRKdQ26cafsz0ajE", "saA2": "iSi0wAlFmxftw33Ylgep", "saA3": "oyTlhesKWqqMpZXGd6Yy",
     "saA4": "dYJL9GDYuIMcfiuMbAPm", "ccA1": "yHLnSS2qQ5JHUF2QONH6", "ccA2": "laQdm8YvnbYWftEeMLjG", "ccA3": "KdaVAZUJ7PLniMErdJkX", "ccA4": "I9LGT8oYkmXSchXsLKli",
     "sbA1": "eHofEf9wErT6cCvLP2g4", "hiA1": "AGWe8EexTS0IIgBPcWYT", "hiA2": "7nmOL4t9MjwV10oQuQ3N", "hiA3": "AoOGP5x5GU6SqR9kretN", "caB1": "jp0eTzI2349gRZ39bEzI",
     "caB2": "k03tLpFGPyaBKOz4xt1w", "caB3": "yA5wdpQeEk4SX0dO5Gp1", "caB4": "lfNLewRdE9Ls5vyapl1g", "tiA1": "1m4c7RWIKZuqq1CV0rvX", "tiA2": "X7SYaibqyPquvrNK6IHk",
     "tiA3": "WRYEtDbnfNn42JLrXkDH", "tiA4": "6tNKzvdiV0NbZs5dJH05", "sqB1": "Hzw8XjR161EaPzBXVd2h", "sqB2": "D3I6gRnv9u45zKZNa8rK", "sqB3": "Hv488sqJocJoOpGrujWU",
     "sqB4": "19ztdewMBtPAEBhqiDJN", "rlC1": "VcqYohZP1ZOQN8tPCcJH", "rlC2": "zhoMUO5ODGsYiB7hSp81", "rlC3": "vZLrH90CxZoNLzfoEB3I", "ckC1": "CSXiJhwikmtl9ef7dhyc",
     "ckC3": "8bN8CJQp3zB8f04fEUlR", "ckC4": "VjwZYq6Aksi0vEJ1miiY", "fiC2": "TUqVV9cTqhxOoCrJbbCa", "fiC3": "rTex84IkFxsAbgcwX8DH", "fiC4": "51SUWb0W4D1czGIybsXe",
     "swC1": "9IpOApRUnaQ3O8ucH4Tu", "swC2": "nHNNnFqABV0aUbXPSMXz", "swC3": "Ft4MwTI9eZA3GsWHWHW8", "swC4": "xaWHYf1tgxVLFhkmUmHM", "hbC1": "bqGwEZ5HFgTJ6DBWn7bZ",
     "hbC2": "KvFdX6fQQ81Whyz4Wkjd", "hbC3": "KdOg8mVABEYuE8h88enX", "hbC4": "7PCTt6EDwbGHiBKjQYii", "spC2": "OEHUm0wbKobf4ZYmcy9y", "spC4": "LlBis0XRwX6ELToNmHBS",
     "boC1": "HtUVq5gymheLDaeY3Xjr", "boC2": "iSfGx0xJCL9BLISx7U1e", "bgC2": "VRzgBbOLcgDf3nUH8He3", "bgC3": "k4IO9V9n3Rh6UrQCZ3Sb", "lbC1": "QR29AcdgelWtm8XYASfR",
     "toC1": "PJJ53Gx5biQkLoHDD1i2", "toC2": "OVaG2R8jXWX6hD8k0FXA", "toC4": "z4g9GmWv63IP1kp3el2Y", "ccC1": "o0Ac52iB1Xxa14kmbf2k", "ccC2": "zRIgX2O9sYnigh8hhaXU",
     "ccC3": "leXT5G0U6ZymIctZFOFL", "ccC4": "ahXptZiIS8i3rrvE6vEx", "crC1": "ash6Wp5jmeMd0aZKqnvp", "crC2": "TqLcRQG1WHvXBViS9txX", "crC4": "gKJyJDGKBaxNU5eFgZ60",
     "hiD1": "omHfh8YTSzWe5Snvxy3G", "hiD2": "TNAoELjZwzNQPZvuW2Kz", "hiD4": "wJAzeDKdsWRnm5vLbIJs", "aaD1": "qd0Va3tRQB9RnTNN2OsA", "aaD4": "7yVEbusz6vXlvHh158Jp",
     "rlD1": "IjXfdvapOAFUuPu8cSpK", "rlD2": "kuZsIQms8eP44LptJgXu", "rlD4": "ZtvWkbvDC2rDWwCMQ4wd", "swD1": "D6D9yNnhTX2dqsyRBfbe", "swD2": "b2dS1ovQJnWD0nTGpSqy",
     "swD3": "BsK7KQfwPf8LBe6IFAIi", "swD4": "nKTbtHpTOuvwROsWB962", "boD1": "R90DzD3TEO3J7kKLwo1t", "boD2": "JT7YD5Tj4P2kLzXPZwUt", "boD3": "bsr1ZPEbCcmZtIWNMnKN",
     "crE1": "gQSeLbTdixCf4XAuGaPz", "crE2": "6J6zjtZu3WQE3jl37OVB", "crE4": "1CtVgxZFnefmW7rk6u9H", "swE1": "gnhobvHbUD8ix16fSbt0", "swE2": "rNcs8YMuDPpsmaanHPy4",
     "swE3": "68tVUhTQb69N8zOywUId", "bpE1": "7aj5Gj3Ff7cqhzjLxxZY", "bpE2": "FbzJwl735xrtW1o8i2Ws", "bpE3": "pvg1hLhYDdxLk1F6OnmB", "riE3": "Xg3cGWsfD76Sd6Y20ThY",
     "snow1": "yXfYGp7YSIkWrSFO0ONm", "snow2": "UHQ2iEpFR8nYP6qx1weT", "coin1": "877oy92LWaozD5hGoU01", "coin2": "swG27c5DqBrNfT4GXxxL"}
# /TAKES
_c = {}
def g(k):
    if k not in _c: _c[k] = gen(T[k])
    return _c[k].copy()
ONLY = sys.argv[1:]
L = Lane("bodies"); ALL = {}
def recipe(f): ALL[f.__name__] = f; return f
def put(name, take, x, *src, why="", **k): L.put(name, take, x, ids=[T[s] for s in src], why=why, **k)

# ---- tricks of this lane ------------------------------------------------------------------------
def at(x, t, pre=0.0015, look=0.05):
    """from the start of the hit that lies near t"""
    i = int(max(0, t - look) * SR); s = x[:, i:int((t + look) * SR)]; e = env(s, 1.0); k = np.nonzero(e > e.max() * 0.12)[0][0]; return x[:, max(0, i + k - int(pre * SR)):].copy()
def hit(k, t, length, tail=None, lows=60, look=0.05): return short(at(eq(g(k), lows=lows), t, look=look), length, tail)
def ramp(x, *dbs):
    n = x.shape[1]; return x * db(np.interp(np.linspace(0, 1, n), np.linspace(0, 1, len(dbs)), dbs))
def sag(x, *semis):
    """tape speed that changes on the way"""
    from scipy.interpolate import CubicSpline
    n = x.shape[1]; c = np.interp(np.linspace(0, 1, n), np.linspace(0, 1, len(semis)), semis); pos = np.concatenate([[0], np.cumsum(2 ** (-c / 12))])
    src = np.interp(np.arange(0, int(pos[-1])), pos, np.arange(n + 1)).clip(0, n - 1); return np.stack([CubicSpline(np.arange(n), ch)(src) for ch in x])
def pan(x, p):
    m = x.mean(0); a = (p + 1) * np.pi / 4; return np.stack([m * np.cos(a), m * np.sin(a)]) * 1.414
def lay(*parts):
    """as mix(), but dB are of the parts' own peaks: for things that must keep their balance"""
    n = max(int(t * SR) + x.shape[1] for x, t, d in parts); y = np.zeros((2, n))
    for x, t, d in parts: i = int(t * SR); y[:, i:i + x.shape[1]] += x / max(peak(x), 1e-9) * db(d)
    return y
def hall(x, t60, air, wet, more):
    """a decaying noise for a hall: there are no walls out there"""
    n = int(t60 * SR); r = np.random.default_rng(53); y = np.pad(x, ((0, 0), (0, int(more * SR)))); h = r.normal(0, 1, (2, n)) * 10 ** (-3 * np.arange(n) / n); h = eq(h, lows=120, highs=air); h[:, :int(.03 * SR)] = 0
    w = np.stack([signal.fftconvolve(c, k)[:y.shape[1]] for c, k in zip(y, h)]); return y + w / max(peak(w), 1e-9) * peak(x) * wet
def tone(k, hz, want):
    """a steady recorded tone, moved to another number of Hz"""
    return varispeed(g(k), 12 * np.log2(want / hz))

# ---- the bosses ---------------------------------------------------------------------------------
@recipe
def big_heart():
    # his heart: ONE lub-dub each; the dub 0.27 s after the lub and three semitones over it, whichever take: the game climbs by whole tones on them and drops on the fourth
    for i, (k, f, b, t) in enumerate([("tiA1", 116.4, "hbC3", .07), ("tiA2", 111.0, "hbC2", .09), ("tiA3", 114.0, "hbC1", .03), ("tiA4", 117.0, "hbC4", .01)]):
        s = 12 * np.log2(155.0 / f); skin = decay(varispeed(at(eq(g(k), lows=50, highs=700), .02), s), .16); body = drive(varispeed(hit(b, t, .42, .3, lows=30), 5), 7)
        x = lay((body, 0, 0), (short(skin, .40), 0, -5), (varispeed(body, 3), .27, -4), (short(varispeed(skin, 3), .40), .27, -9))
        put("big_heart", i, tidy(x, tail=.12), k, b, why="one lub-dub; the dub at 0.27 s, a minor third up; the skin on it is at 155 Hz and 184 Hz")
@recipe
def tread():
    for i, (k, t, b) in enumerate([("trA1", .82, "trB1"), ("trA4", .72, "trB2"), ("trA3", .58, "trB3")]):
        top = short(at(eq(g(k), lows=45), t), .95, .35); sub = short(varispeed(at(g(b), .11), 13), .8, .4)
        put("tread", i, tidy(drive(lay((top, 0, 0), (eq(sub, lows=38), 0, -5)), 3), tail=.25), k, b, why="one boot of his, and the crust it goes through")
@recipe
def comb():
    for i, k in enumerate(["coA1", "coA2", "coA3", "coA4"]):
        x = tidy(eq(at(g(k), .02), lows=200), tail=.5); r = root(x)[0]; put("comb", i, x, k, root=round(r, 2), why="one tooth of a tired music box")
@recipe
def phone_ring():
    x = eq(g("phA2"), lows=250); a = at(x, .37, look=.03)
    def burst(n, tail):
        s = cut(a, 0, n); e = cut(a, 1.22, 1.22 + tail); k = int(.02 * SR); w = np.linspace(0, np.pi / 2, k); j = np.concatenate([s[:, :-k], s[:, -k:] * np.cos(w) + e[:, :k] * np.sin(w), e[:, k:]], 1); return j
    y = np.zeros((2, int(1.6 * SR)))
    for t, tail in ((0, .5), (.5, .69)):
        b = burst(.39, tail); i = int(t * SR); b = fade(b, .0005, .2)[:, :y.shape[1] - i]; y[:, i:i + b.shape[1]] += b
    put("phone_ring", 0, tidy(y, tail=.3), "phA2", why="two rings, the second at 0.50 s")
@recipe
def pick_up():
    for i, (k, t, n) in enumerate([("puA1", .01, .3), ("puA2", .13, .45)]):
        line = fade(cut(tone("beA4", 1001, 425), .3, .95 if i == 0 else 1.05), .03, .3); line = radio(line, dirt=4, hiss=-26, seed=i + 3)
        put("pick_up", i, tidy(lay((hit(k, t, n, lows=90), 0, 0), (line, .16 if i == 0 else .27, -15)), tail=.2), k, "beA4", why="off the hook, and a line with nobody on it: its tone is 425 Hz")
@recipe
def aah():
    for i, (k, t) in enumerate([("aaD4", .0), ("aaD1", .055), ("aaA3", .10)]):
        x = eq(at(g(k), t) if t else g(k), lows=180); x = fade(cut(x, 0, 1.3), .008, .55); r = root(x)[0]; x *= .89 / peak(x)
        put("aah", i, x, k, root=round(r, 2), hold=[.25, .70], why="a small creature's one sung note")
@recipe
def rip():
    tear = fade(varispeed(cut(eq(g("riE3"), lows=80), .74, 1.39), -4), .006, .05); thud = drive(varispeed(hit("hbC4", .01, .4, .3, lows=30), 5), 6); snow = cut(eq(gen(T["snow1"]), lows=700, highs=7000), 3, 4.6)
    slump = fade(cut(eq(g("crE1"), lows=50), .70, 1.2), .005, .3)
    y = lay((ramp(tear, -8, -3, 0), 0, -2), (thud, .82, 0), (slump, .80, -1), (fade(snow, .25, 1.0), .80, -17)); put("rip", 0, tidy(y, tail=.5), "riE3", "hbC4", "crE1", "snow1", why="a seam goes, he drops, and there is a set in there without a picture", slow=True)
@recipe
def sob():
    for i, k in enumerate(["soA2", "soA3", "soA1"]):
        put("sob", i, tidy(varispeed(eq(at(g(k), .07), lows=120), -1 - i), tail=.12), k, why="hoo, hoo, hoo: something very big having a small cry", slow=True)

# ---- the neighbours -----------------------------------------------------------------------------
@recipe
def nest():
    for i, (k, t, h) in enumerate([("neA1", .457, "hiA3"), ("neA2", .50, "hiA1"), ("neA4", .141, "hiA2"), ("neA3", .667, "hiA3")]):
        up = varispeed(eq(at(g(h), {"hiA3": .12, "hiA1": .22, "hiA2": .27}[h]), lows=220, highs=2200), 3 + i % 3)
        put("nest", i, tidy(lay((hit(k, t, .3), 0, 0), (short(up, .22, .12), .15, -7)), tail=.08), k, h, why="a lid that has been on for forty years, and somebody inside who says hup")
@recipe
def beep():
    for i, (k, a, f) in enumerate([("beA1", .06, 1033), ("beA4", .0, 1001)]):
        b = varispeed(g(k), 12 * np.log2(985 / f)); key = hit("beA3", .16, .12, .06, lows=150); off = hit("beA3", .265, .14, .08, lows=150)
        t = cut(b, .3, .77); put("beep", i, tidy(lay((key, 0, -2), (fade(t, .004, .012), .05, -5), (off, .70, -4)), tail=.05), k, "beA3", why="a key, the tone, a key")
@recipe
def sonar():
    for i, k in enumerate(["snA1", "snA3"]):
        p = at(eq(g(k), lows=300), .01); parts = []
        for t, f, d, n in ((0, 1175, 0, .24), (.27, 1397, -1, .22), (.47, 1760, 0, .42)): parts.append((fade(decay(varispeed(p, 12 * np.log2(f / 839)), .07 if n < .4 else .10)[:, :int(n * SR)], .001, .05), t, d))
        put("sonar", i, tidy(lay(*parts), tail=.1), k, why="three pings that climb, 0 / 0.27 / 0.47 s: about to fire")
@recipe
def choke():
    put("choke", 0, tidy(short(eq(g("chA1"), lows=120), 1.0, .4), tail=.1), "chA1", why="it gets hold of something too big")
    put("choke", 1, tidy(short(at(eq(g("chA4"), lows=120), .54), .85, .35), tail=.1), "chA4", why="the same, and it was a sock")
@recipe
def bag():
    for i, (k, t) in enumerate([("baA1", .79), ("baA2", .47)]):
        c = [(pan(short(eq(varispeed(gen(T[n]), s), lows=900), .2, .15), p), tt, d) for n, s, p, tt, d in (("coin1", 0, -.5, .30, -21), ("coin2", 3, .4, .43, -24), ("coin1", 5, .6, .62, -27))]
        crackle = fade(cut(eq(g("swE1" if i == 0 else "swE2"), lows=600, highs=8000), .3, .85), .01, .3)
        put("bag", i, tidy(lay((hit(k, t, .55, .4), 0, 0), (crackle, .05, -11), *c), tail=.1), k, "swE1", "swE2", "coin1", "coin2", why="the bag goes, dust, and what was in it")
@recipe
def shush():
    for i, (k, t) in enumerate([("shA1", .17), ("shA2", .16), ("shA3", .14)]):
        x = cut(eq(g(k), lows=400), t, t + 1.0); x = varispeed(x, -3.5 + .5 * i); put("shush", i, tidy(eq(fade(x, .012, .4), highs=9000, bell=[(3800, -5, 1.0)]), tail=.2), k, why="a librarian")
@recipe
def sweets():
    for i, (k, t, e, a, r, b) in enumerate([("swD2", .10, "swE1", .39, "swC2", .33), ("swD3", .035, "swE2", .22, "swC4", .36), ("swD1", .02, "swE3", .68, "swC3", .38), ("swD4", .045, "swE1", .39, "swC1", .62)]):
        crackle = fade(cut(eq(g(e), lows=500), a, min(a + .5, .98)), .003, .25); sweet = fade(cut(eq(g(r), lows=1000), b, b + .5), .004, .3)
        put("sweets", i, tidy(lay((varispeed(hit(k, t, .3, .15), -2), 0, 0), (crackle, .01, -4), (sweet, .06, -3)), tail=.08), k, e, r, why="a stick on a paper donkey, and what is in it")
@recipe
def giggle():
    for i, (k, t, n) in enumerate([("giA2", .06, 1.0), ("giA3", .14, 1.0), ("giA1", .52, 1.05)]): put("giggle", i, tidy(short(at(eq(g(k), lows=200), t), n, .25), tail=.1), k, why="the donkey got away with it", slow=True)
@recipe
def hold_suction():
    x = cut(eq(g("suA2"), lows=70), .6, 4.9); x = loop(x, .8); put("hold_suction", 0, x * (.7 / peak(x)), "suA2", loop=True, why="a vacuum cleaner that has seen you")

# ---- the door -----------------------------------------------------------------------------------
def strokes():
    a = varispeed(at(eq(g("dbA1"), lows=90), .01), 76 - 75.21); b = varispeed(at(eq(g("dbB1"), lows=90), .27), 72 - 75.71)
    return lay((short(a, 3.6, 1.5), 0, 0), (short(b, 3.9, 1.5), .62, .5))
@recipe
def doorbell(): put("doorbell", 0, tidy(strokes(), floor=-60, tail=.6), "dbA1", "dbB1", why="ding (E5) and, at 0.62 s, dong (C5); dry: the planet is arithmetic")
@recipe
def bell_afar():
    b = strokes(); y = np.zeros((2, int(7.5 * SR)))
    def put_(x, t, g_): i = int(t * SR); n = min(x.shape[1], y.shape[1] - i); y[:, i:i + n] += x[:, :n] * g_
    for p, t, gg in ((-.6, 0, .62), (.6, .031, .55)): put_(pan(eq(b, lows=250, highs=1300), p), t, gg)
    for t, fc, gg in ((1.5, 1000, .3), (3.0, 700, .13)):
        for p, late in ((-.85, 0), (.85, .047)): put_(pan(eq(b, lows=250, highs=fc), p), t + late, gg)
    x = hall(y, 5.6, 1700, .85, .35); put("bell_afar", 0, tidy(fade(x[:, :int(7.6 * SR)], .004, 2.5), floor=-60, tail=1.5), "dbA1", "dbB1", why="the same two strokes from further off than one can see, and round the planet once more", slow=True)
@recipe
def bell_push():
    for i, (k, t, n) in enumerate([("bpE3", .003, .3), ("bpE2", .02, .4), ("bpE1", .085, .3)]): put("bell_push", i, tidy(hit(k, t, n, .2, lows=150), tail=.06), k, why="his thumb on the button: brass, on a spring")
@recipe
def ajar():
    x = at(eq(g("ajA2"), lows=60), .16); put("ajar", 0, tidy(lay((short(x, .7, .4), 0, 0), (fade(cut(eq(g("ajA2"), lows=90), .84, 1.7), .03, .3), .45, -9)), tail=.3), "ajA2", why="latch, bolt, a hand's breadth of hinge")
@recipe
def door_shut():
    fl = [(short(at(eq(g("flA3"), lows=200), t), .09, .05), tt, d) for t, tt, d in ((.08, .20, -13), (.19, .335, -17), (.32, .435, -21), (.48, .51, -26))]
    put("door_shut", 0, tidy(lay((hit("dsA4", .40, .8, .5, lows=45), 0, 0), *fl), tail=.2), "dsA4", "flA3", why="a good door, and a small flap that has to have the last word")

# ---- camp ---------------------------------------------------------------------------------------
@recipe
def gavel_tock():
    for i, (k, t) in enumerate([("gaA1", .055), ("gaA3", .07), ("gaA4", .11)]):
        a = hit(k, t, .28, .2, lows=110); put("gavel_tock", i, tidy(lay((a, 0, 0), (varispeed(a, -1), .118, -6)), tail=.08), k, why="two tocks, 0.118 s apart, and nothing more to be said")
@recipe
def lamp_on():
    x = at(eq(g("laA1"), lows=45), .48, look=.04); put("lamp_on", 0, tidy(ramp(short(x, 3.0, 1.2), 0, 4, 8), floor=-60, tail=.8), "laA1", why="a big lamp comes on")
@recipe
def set_on():
    snow = cut(eq(gen(T["snow2"]), lows=300, highs=8000), 2, 3); put("set_on", 0, tidy(lay((hit("soN1", .16, .5, .3), 0, 0), (fade(snow, .15, .5), .12, -17)), tail=.2), "soN1", "snow2", why="the set comes on")
@recipe
def set_off():
    w = sag(cut(tone("beA4", 1001, 1500), .2, .75), 0, -8, -20, -34); z = sag(fade(cut(eq(gen(T["snow2"]), lows=300, highs=9000), 2, 2.25), .004, .1), 0, -12, -26)
    put("set_off", 0, tidy(lay((hit("soF3", .07, .3, .15), 0, 0), (fade(w, .004, .25), .03, -8), (z, .03, -13)), tail=.15), "soF3", "beA4", "snow2", why="the set goes off: a switch, and the picture falls into a dot")
@recipe
def gravel():
    for i, (k, t, n) in enumerate([("grA1", .22, 1.2), ("grA4", .20, 1.15), ("grA3", .32, 1.1)]): put("gravel", i, tidy(fade(cut(eq(g(k), lows=70, highs=9000), t, t + n), .02, .5), tail=.12), k, why="a stone goes a finger's breadth through wet gravel", slow=True)
@recipe
def salad():
    for i, (k, t, n) in enumerate([("saA1", .16, .4), ("saA2", .25, .36), ("saA3", .22, .36), ("saA4", .28, .38)]): put("salad", i, tidy(hit(k, t, n, .12, lows=120), tail=.05), k, why="salad, by somebody who has all night")
@recipe
def flap():
    for i, (k, t) in enumerate([("flA2", .09), ("flA3", .08), ("flA4", .12)]): put("flap", i, tidy(hit(k, t, .55, .25, lows=70), tail=.08), k, why="the flap in the door falls back into its frame")
@recipe
def kitchen_clock():
    for i, (t, s) in enumerate(((1.03, 0), (2.05, -3))): put("kitchen_clock", i, tidy(varispeed(hit("ckA2", t, .11, .08, lows=250), s), tail=.03), "ckA2", why="tick" if i == 0 else "tock")
@recipe
def chair():
    for i, (k, a, c, b) in enumerate([("crE1", .72, "crC4", .40), ("crE2", .77, "crC2", .44), ("crE4", .835, "crC1", .40)]):
        whump = fade(cut(eq(g(k), lows=55), a, a + .5), .005, .25); sq = fade(cut(varispeed(eq(g(c), lows=300), 5), b * .749, b * .749 + .42), .02, .2)
        put("chair", i, tidy(lay((drive(whump, 4), 0, 0), (sq, .10, -9)), tail=.08), k, c, why="canvas takes his weight, and the frame says something about it")
@recipe
def clang():
    for i, (k, t) in enumerate([("clA1", .10), ("clA3", .14)]): put("clang", i, tidy(varispeed(hit(k, t, 2.2, 1.2, lows=150), -3 * i), floor=-56, tail=.5), k, why="a knock on the mast")

# ---- the small planet ---------------------------------------------------------------------------
@recipe
def caught():
    for i, (k, t, s) in enumerate([("caB1", .06, 0), ("caB2", .17, 2), ("caB3", .01, 1), ("caB4", .12, 3)]):
        ring = short(at(eq(varispeed(g("clA1"), s + 3), lows=700), .06), .3, .25); put("caught", i, tidy(lay((drive(hit(k, t, .16, .08), 6), 0, 0), (ring, .004, -25)), tail=.08), k, "clA1", why="leather, a palm, a ring of steel")
@recipe
def whistle():
    put("whistle", 0, tidy(short(at(eq(g("wsA3"), lows=250), .33), 1.27, .2), tail=.06), "wsA3", why="one short, one long", slow=True)
    x = eq(g("wsA1"), lows=250); x = at(x, .22); put("whistle", 1, tidy(lay((fade(cut(x, 0, .19), .004, .05), 0, -1), (fade(cut(x, .25, 1.1), .02, .25), .27, 0)), tail=.06), "wsA1", why="one short, one long", slow=True)
@recipe
def clack():
    for i, (k, t, c, u) in enumerate([("ccC1", .27, "ccA1", .20), ("ccC2", .30, "ccA2", .385), ("ccC3", .27, "ccA3", .17), ("ccC4", .01, "ccA4", .06)]):
        a = lay((hit(k, t, .13, .08, lows=120, look=.04), 0, 0), (hit(c, u, .08, .05, lows=300, look=.03), 0, -9)); put("clack", i, tidy(lay((a, 0, 0), (varispeed(a, -1.5), .10, -3)), tail=.03), k, c, why="a wheel over a join, and the wheel behind it")
@recipe
def school_bell(): put("school_bell", 0, tidy(eq(g("sbA1"), lows=300), floor=-56, tail=.5), "sbA1", why="a brass handbell")
@recipe
def hic():
    for i, (k, t, n) in enumerate([("hiD2", .07, .42), ("hiD4", .04, .50), ("hiD1", .01, .38)]):
        x = varispeed(hit(k, t, n, .15), -5); y = hall(np.pad(x, ((0, 0), (0, int(.6 * SR)))), .7, 1800, .12, .5); put("hic", i, tidy(fade(y, .002, .3), tail=.2), k, why="a planet has the hiccups")
@recipe
def boing():
    for i, (k, b) in enumerate([("boD1", "boC2"), ("boD3", "boC1"), ("boD2", "boC2")]): put("boing", i, tidy(lay((hit(k, .0, .85, .4, lows=45), 0, 0), (hit(b, .0, .4, .3, lows=45), 0, -6)), tail=.1), k, b, why="a ball five metres across meets a floor")
@recipe
def sproing():
    for i, k in enumerate(["spC2", "spC4"]): put("sproing", i, tidy(varispeed(hit(k, .05 if i == 0 else .0, 1.6, .7, lows=60), 1), tail=.2), k, why="a spring as thick as a leg")
@recipe
def squeak():
    for i, (k, a, b, s) in enumerate([("sqB1", .11, .30, 0), ("sqB2", .30, .55, 2), ("sqB3", .05, .22, -2), ("sqB4", .40, .70, 1), ("sqB2", .09, .28, -3)]): put("squeak", i, tidy(varispeed(eq(fade(cut(g(k), a, b), .006, .05), lows=300, bell=[(3500, -3, .8)]), s), tail=.03), k, why="a finger along a balloon")
@recipe
def bang():
    for i, (k, b, t, s) in enumerate([("bgC2", "bgA3", .04, 0), ("bgC3", "bgA1", .155, 1), ("bgC2", "bgA4", .0, 3)]): put("bang", i, tidy(lay((varispeed(hit(k, .0, .5, .35), s), 0, 0), (hit(b, t, .2, .1), 0, -3)), tail=.1), k, b, why="a balloon that bursts")
@recipe
def raspberry():
    for i, (k, t, n) in enumerate([("raA1", .32, .24), ("raA2", .34, .27), ("raA3", .39, .42), ("raA4", .14, .46)]): put("raspberry", i, tidy(varispeed(hit(k, t, n, .06, lows=80), 0), tail=.04), k, why="a balloon let go of")
@recipe
def last_breath():
    x = fade(cut(eq(g("lbC1"), lows=500), .05, 1.55), .02, .5); x = sag(x, -5, -7, -11, -19); a = fade(cut(eq(g("lbA2"), lows=300), .1, 1.6), .03, .7)
    put("last_breath", 0, tidy(eq(lay((ramp(x, 0, -2, -7, -18), 0, 0), (ramp(a, 0, -3, -14), 0, -15)), highs=6500), tail=.3), "lbC1", "lbA2", why="the very last air out of it, a little sad", slow=True)
@recipe
def rattle():
    A, B, C, D = ("rtA1", .06), ("rtA2", .61), ("rtA3", .78), ("rtA4", .45)
    for i, (a, b, c) in enumerate([(A, C, D), (B, A, C), (C, D, A), (D, B, C)]):
        put("rattle", i, tidy(lay((hit(*a, .3, .12, lows=200), 0, 0), (hit(*b, .3, .12, lows=200), .21, -2), (hit(*c, .3, .15, lows=200), .33, -5)), tail=.06), a[0], b[0], c[0], why="a tin mouse at a run")
@recipe
def wound():
    for i, (k, a) in enumerate([("woA1", .26), ("woA4", .22), ("woA1", .33)]): put("wound", i, tidy(varispeed(short(at(eq(g(k), lows=300), a, look=.03), .56, .06), -3 + i), tail=.03), k, why="its key")
@recipe
def tock():
    for i, (k, t, l, u) in enumerate([("toC1", .555, "toA2", .13), ("toC2", .385, "toA3", .14), ("toC4", .315, "toA4", .01)]):
        put("tock", i, tidy(lay((varispeed(hit(k, t, .35, .2, lows=400), -14), 0, 0), (hit(l, u, .5, .35, lows=45), 0, -5)), tail=.1), k, l, why="two marbles as big as sheds")
@recipe
def rolling():
    for i, (k, a, l, b) in enumerate([("rlD4", 1.0, "rlC1", .8), ("rlD1", 1.2, "rlC2", 2.0), ("rlD2", 1.6, "rlC3", 1.2)]):
        x = lay((cut(eq(g(k), lows=50), a, a + .95), 0, 0), (cut(varispeed(eq(g(l), lows=300, highs=9000), -5), b, b + .95), 0, -9)); n = x.shape[1]; w = np.ones(n); u = int(.22 * SR); d = int(.33 * SR)
        w[:u] = np.sin(np.linspace(0, np.pi / 2, u)); w[-d:] = np.cos(np.linspace(0, np.pi / 2, d)); x *= w; put("rolling", i, x * .89 / peak(x), k, l, why="a glass ball rolls; laid over one another", slow=True)
@recipe
def creak():
    for i, (k, a, s, c) in enumerate([("sqB1", .10, -19, "ckC4"), ("sqB1", .38, -16, "ckC1"), ("sqB1", .22, -21, "ckC3")]):
        x = cut(varispeed(eq(cut(g(k), a), lows=300), s), 0, .85); x = eq(x, highs=2600); r = fade(cut(eq(g(c), lows=150), .35, 1.2), .02, .2)
        put("creak", i, tidy(lay((fade(ramp(x, -8, 0, -4), .03, .25), 0, 0), (r, 0, -14)), tail=.06), k, c, why="a rubber glove as big as a car closes", slow=True)
@recipe
def fingertip():
    for i, (k, t) in enumerate([("fiC2", .385), ("fiC3", .195), ("fiC4", .215)]): put("fingertip", i, tidy(fade(varispeed(hit(k, t, .5, .3, lows=45), -3), .008, .2), tail=.1), k, why="a sandbag set down on felt")
@recipe
def plink():
    for i, k in enumerate(["plA1", "plA4"]): put("plink", i, tidy(eq(at(g(k), .005), lows=180), floor=-56, tail=.4), k, root=66.05, why="one bar of a toy piano (its own note is 369 Hz)")

for n in ONLY or ALL: ALL[n]()
if not ONLY: L.done()
