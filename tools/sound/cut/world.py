#!/usr/bin/env python3
"""cut/world.py: the WORLD lane: the buttons, the treasure, the creatures, the bosses, the air. gen/ -> out/ + lanes/world.json.
   python cut/world.py            everything
   python cut/world.py coin tank  only these names (does not write the ledger)"""
import sys, os; sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
from kit import *
# TAKES
T = {"whA1": "Ela9uqhEj6RzVI8DyMEf", "whA2": "r6W48Y9BB3c6g5VSQhAh", "whA4": "WTkGHvxRPn2XNR5hbEp4", "whB1": "Mur8T6bnjdpUn6nGVJtF", "whB3": "j74cdHf7iH2aWNyIULhZ",
     "whC1": "ZnEP858NE2sNe43jPVec", "whC2": "hAQO7HsLlEkvOmU5T0vo", "whC3": "6HVHG0BU1AIShf5S8O9k", "whC4": "y4FPzWWG9YT891OoGVcd", "whD1": "iHghUTLSgnSoMUV2sujp",
     "whD3": "iVC9QHT6rS684QhhrX1r", "whD4": "rRyM5QGHkWLOaEAWJKYC", "tankB1": "oOfijQl0hehrxfDzKP1v", "tankB4": "Opkrc9vanwDvAlBGWsz0", "deal1": "VFVOn4hmPSXKp3PlliVP",
     "deal2": "Ipq89jZvXFG6Ug968P5g", "deal3": "9AfOVdkMuyul8pl3Xb7Y", "deal4": "LB3nCG7PpYoOx0zPU0u4", "pick1": "CmGGPHRsCNzoV0CokgzH", "pick2": "2G6rVfQICgiEflEEUNvV",
     "pick3": "fXv6AI9VdwZomPyLRV7E", "pick4": "PqSzumkfiyLqFjAIiOLK", "deny1": "Gho2KdRLd22vc7zvcrLd", "deny2": "ReJubJVVr26s6eknTXRg", "deny4": "WViQrAo8T8nk06LMbka5",
     "tally1": "TcV0MxrPtFB46phRLlY4", "tally2": "rQh9RbXS3STjv0skAGXL", "tally4": "6SgZZUGuj2RZpPfTx1zQ", "stamp1": "aBzJnCuU1VNiAUF2i0sC", "stamp2": "yffixjq61Xh5y1LYeaqz",
     "stamp3": "7HQUYzi8BC47sPg1FaTD", "stamp4": "VPsFR3tPCqzghcoL62LG", "open1": "GpA32mu5cz9rwgRzHic2", "open2": "KPFwbrB6KaPvCjZWdLvj", "open3": "PZpXFqPL2lJWwCxJmMWc",
     "close1": "u3G5MMgTeGj1Jd0aVwFD", "close3": "hJXc85VTW4qjAKdJMXf3", "close4": "R8Y5I3zF9iHyllFdn54M", "chest1": "TEEF7b98uagdldTKdb6B", "chest2": "PjrMZ18IXenwB1bwGKyV",
     "chest3": "q1iqY8k80l1xoe7y5mBK", "cpop1": "SaW2VoaqYxz8k4ACARIa", "cpop2": "Gxb81NmsfGW6iMzWqIbR", "cpop3": "KzOAUPZrOJYExC53JK0w", "munch1": "DHu1iknt1t9ObDl0Hwr1",
     "munch3": "JOtl7bndGyLro8pNCCsx", "munch4": "18BpGcZvONsKoj2zuVWg", "shrine1": "Cb7HdDHW5KVkrgPBA7MC", "shrine3": "v79GVXZ6PjosNZwCMfoX", "flash1": "TqSIVhD6EXED7NT8ToBZ",
     "flash2": "3y4ccJqHNx0KHj1Lp7gx", "flash4": "U47m9CwLW24ONwErIXYr", "tele2": "e4OMo0MRv29WGaEwwXgs", "tele4": "39u4JfK7ZMe8pLj9Lfdi", "chomp1": "ClkvJgR5DSnmsrZ85FTR",
     "chomp2": "fEGKsPUGxUiRWu7LIsDn", "chomp3": "oNd6yU7qBopkcHy4NlFd", "chomp4": "fP8IuudZZV94Nsi0EHMp", "tag1": "RbRrmOj8swB7K4B4xQKH", "tag2": "LME1msOXnzMttNl5Xyzo",
     "rworm1": "bqcOVRw760tJe9ujL1HC", "rworm2": "ubGAOBJ0SvFoq1X2UGDp", "rworm3": "TtLoLz5N8ZYi9iFFi9t8", "rworm4": "BKDFX1BUUH8O7Trwkf1i", "rjr2": "7SIfLGZKeJmGIae3RiqW",
     "rjr3": "hqe12SEwsTukW2bUOjzQ", "rjr4": "R2DeCTrmqKTe1DRrI5OO", "rjud1": "Zku2aL2xrppivL9UhkD8", "rjud2": "rjZHaPA9rHSB2VNMrVtj", "rjud3": "SsKJkJitofjufe2tN97X",
     "rjud4": "MvUe9FHb0Sjrl6QtGqYs", "relite1": "LEX1G96LMXHKVWTC7ats", "relite2": "HHWywb2RTBmydwzxDDM8", "relite3": "IioJMETlXj2Wxf2m3rCU", "relite4": "XusgLGCmDi3Q4sB1RfLk",
     "aworm2": "nahqL3H2Eu5iSJRQzvrO", "ajud2": "qgQv8Kktz5AIhQoxoWaY", "ajud3": "bmxTKAi8S0JxjPzjnWb4", "dworm1": "69gf1mpF0pFSLi5BgmXq", "dworm3": "PRG6rz3DLEVxKu4S04mV",
     "bonkw1": "IRIMe8CHUoKHcn7sX7IA", "bonkw2": "MLPB83oczuFZViaUbbVb", "bonkw3": "Z0oH3EVYp8gBCwU4QraA", "bonkw4": "f2vbYq586OiFv0H12I1x", "djud1": "t5bBSYn409YitC69ZNdO",
     "djud3": "wbsRKwGXuu5eH95YyegJ", "bonki1": "HOeszHemOu2CcpWFDOUQ", "bonki2": "QaEmUSF0t8QjBXeRSIq4", "bonki3": "6UHpu2Cby3UtB2Ul8FZV", "bonki4": "A42gd36XPnFsn9xQ7kmp",
     "srise1": "Jsdnun2cBjgd9SLJM59V", "srise2": "aKQFZ0CuSQ7ntUAggKNr", "rew2": "sB4vGNJd3IOKEh6zWi9J", "rew3": "3nIZgok4OsPoqXaLSjdt", "airt2": "EFZB9F1mwqqqgr6vBuWi",
     "airm2": "O9iGCir8XMGxVUwsfErq", "airm4": "STgzwNFBBaiwQWQW0THe", "aira3": "tSCSqQvPReh49WbEYqFR", "aird1": "USjd8JFgMgAO0ndMAaHW", "aird3": "JT5W2EhpZVNQdZJTmJbT",
     "murm1": "ntE9CevDOuEyzQqgwy0A", "murm2": "U6AhJBC6yp4Md4llN7e8", "murm3": "QxEaQjzYQDT85txqUA4G", "mura2": "QJ55Bv5hEq8mL70GaDK7", "mura3": "Nhu6H5WQZVWeKY3xAHP7",
     "mura4": "gsYPDm3fqcujz82yxF39", "hrad1": "In16NhKuBIYuoiOmRFvJ", "hrad2": "Sde4gF0aSQ4dsVDb9pVN", "hrad3": "ljviet7y9olziRQBoYMK", "hrad4": "Y6gLBkpBnFppQ5WlA6lP",
     "brea2": "lsGBkdmEFmDczteAZfXE", "brea3": "Sf4FW3VFAdp7RbH0ueVd", "hrtB1": "jbDZVJsa283QTda8h816", "hrtB2": "szEXypns0uiGSXAyO5mP", "hrtB3": "YI3eBcEOulkM02GH1Ilt",
     "tap1": "eGplsa9srBy1rdtJugD2", "tap2": "ka0CvkukKx8NJiV3Caij", "tap3": "b0oPFPKyyYiqqlDOSiwW", "tap4": "wsUJiFUl7o5NtT3kL1pc", "siren1": "XqCgy9mkcwWZICFfJ1lp",
     "siren3": "IE22XeWSAVthGSCdub4M", "siren4": "ODhLv5fiPSnRlZ5ydH6a", "sql1": "NFsUaJEwS1GmBoKJ9iYy", "sql2": "Cj4znGlTrAuCukYWWIgn", "sql3": "ofjQ5KEboT0q2QjQsQJB",
     "sql4": "69RfWFpWFmWwZf3UYFIP", "servo1": "gp6IpE4hNwbmnLLR5aVq", "servo2": "ZUoq2QJlPnKxq7lFVEUi", "servo3": "kZ8NIasv38rJ9qePo28O", "servo4": "aKTuOkqwaVMAOhbB4CW5",
     "horn1": "USFYJ2P31voNh8ZUhjvq", "horn2": "nr5nv8iOrEaEgx1gb0Cx", "horn3": "UukwAT70Tywvh7q5ERtO", "horn4": "LQh4v1wti1ucWPzxytf4", "relB1": "Z5zggfkAsGolKR2W1aib",
     "relB2": "A7MolywBlR9kALGyFS6R", "relB3": "tL83KY5l7GenxDDIuX0u", "relB4": "pcrURUj3PZhlzcKWzpWx", "runup1": "yJbIwWvERznfz8IS32S6", "runup2": "IS0Tyaj3ddznma5Yh9rR",
     "runup4": "oFW6Hkx0gAK9CnXmf4SD", "creak1": "Nwl7DRHHNFu7ePfJ3e0F", "creak2": "ZC00SmHgdwvXekCERS33", "creak3": "8yyoDCmeB8WZ4rV0jMNL", "bead1": "BQVFzGCENSvOedMvBlcw",
     "bead2": "h3mbFvvswcY3hNm5KfW2", "bead3": "mfVUweln9gySqWSj2qi9", "bead4": "kjP2Yfvc7xUQLIhyMntO", "istep1": "0oOLVo9fAUbGmC8MYNUa", "istep2": "ObHmyBWZwbPOcfI0nIAH",
     "istep3": "hhsydkgQe6vmklaRrWrr", "istep4": "ql4JWbnLHcVPZnNR5QRX", "quake1": "6DxqOSszeHBLSA42XONK", "quake2": "yEnMvjqFz4bQrE8Zrphj", "gavB1": "LRCK12aR81xcGtaBKgC2",
     "gavB2": "grlTf7L4xzZjx86tvMYI", "gavB3": "ClHBmOvK2sRfPVQpyteJ", "gavB4": "ys2P1KL2SA8a8lcro1OE", "riser3": "t5IGkcbXo9DfzLcOufYQ", "riser4": "rHhIw5JrI3m9HXeQqCSZ",
     "crun1": "0GemBb9hN8alhiioALga", "crun2": "kyYEgg4bd37kAJt34KwL", "crun3": "vv5xwgMsqIr59n4l4cix", "beepB1": "Ae0aMbXpTF96ASwn5L0R", "beepB3": "7pBULSgFawSYdicU8Jbl",
     "beepB4": "4yDP3D3gPvdeheguXxlM", "coinC1": "877oy92LWaozD5hGoU01", "coinC2": "swG27c5DqBrNfT4GXxxL", "coinC3": "mGvJHEp0ZCljSNckOYDS", "coinC4": "Im3ltjZjPSN6n0cvH5NG",
     "dron1": "fWgPT15dbGpDJPp7lAyW", "iron1": "OgMl948lag8vqLAyag9t", "iron3": "Fo8kNe8xbI0JD7Xqffde", "murE1": "vSrkjOJJJuCJFFTiUp0q",
     "whF2": "DzVFvKkCTV4Q46GfhM6b", "breA1": "8Cd4joW4gWGV3259X8H0", "djud2": "Bp7xST2sNc5rk4bbluxT", "djud4": "Ld4YBnxBDCIUVU6EUOIq",
     # borrowed from the FIGHT lane's shelf: its cushions and springs, for what goes out of the bosses
     "rasp2": "azAuzmy8z0fCSMi8SkDn", "rasp3": "sQFH44SXfHA93an0D5r6", "rasp4": "B967VJmQAiAHvC2IK2Mo", "boing1": "nssno2ryLKV0NXfnfhjA", "boing3": "dANasAqBOJCMjV3ZyuDM", "boing4": "bc0t7QW3w6BohNl9gtfc", "ruler1": "Y19Sd1f35ddE29xRbh0b"}
# /TAKES
_c = {}
def g(k):
    if k not in _c: _c[k] = gen(T[k])
    return _c[k].copy()
ONLY = sys.argv[1:]
L = Lane("world"); ALL = {}
def recipe(f): ALL[f.__name__] = f; return f
def put(name, take, x, *src, why="", **k): L.put(name, take, x, ids=[T[s] for s in src], why=why, **k)

# ---- tricks of this lane ------------------------------------------------------------------------
def warp(x, *semis):
    """tape speed that changes on the way: warp(x, 0, -7) sags a fifth; warp(x, 0, 2, -9) rises first"""
    n = x.shape[1]; c = np.interp(np.linspace(0, 1, n), np.linspace(0, 1, len(semis)), semis); pos = np.concatenate([[0], np.cumsum(2 ** (-c / 12))])
    out = np.arange(0, int(pos[-1])); src = np.interp(out, pos, np.arange(n + 1)).clip(0, n - 1)
    from scipy.interpolate import CubicSpline
    return np.stack([CubicSpline(np.arange(n), ch)(src) for ch in x])
def ramp(x, *dbs):
    """a level that changes on the way, in dB"""
    n = x.shape[1]; return x * db(np.interp(np.linspace(0, 1, n), np.linspace(0, 1, len(dbs)), dbs))
def away(x, fall=-4, quiet=-16, far=1500):
    """goes away into space: sags, gets quieter, loses its top"""
    y = ramp(warp(x, 0, fall * 0.4, fall), 0, quiet * 0.25, quiet); d = eq(y, highs=far); w = np.linspace(0, 1, y.shape[1]) ** 1.3; return y * (1 - w) + d * w
def at(x, t, pre=0.0015, look=0.05):
    """from the start of the hit that lies near t"""
    i = int(max(0, t - look) * SR); s = x[:, i:int((t + look) * SR)]; e = env(s, 1.0); k = np.nonzero(e > e.max() * 0.12)[0][0]; return x[:, max(0, i + k - int(pre * SR)):].copy()
def hit(x, t, length, tail=None): return short(at(x, t), length, tail)
def rnd(*parts, secs_):
    """lay parts (audio, seconds, dB) round a loop of this length: what runs over the end comes in at the beginning"""
    n = int(round(secs_ * SR)); y = np.zeros((2, n))
    for x, t, d in parts:
        x = level(x) * db(d); i = (int(t * SR) + np.arange(x.shape[1])) % n
        for c in (0, 1): np.add.at(y[c], i, x[c])
    return y
def even(x, amount=0.6, secs_=1.0):
    """a loop with its swells pressed flat, so nothing sticks out and nothing gives away where it comes round"""
    n = int(secs_ * SR); e = (x ** 2).mean(0); e = np.concatenate([e[-n:], e, e[:n]]); w = np.hanning(n); e = np.sqrt(signal.fftconvolve(e, w / w.sum(), "same").clip(1e-14))[n:-n]
    return x * (np.median(e) / e) ** amount
def steady(x, amount=.8, secs_=.2):
    """a single performance held up to one strength from beginning to end"""
    e = env(x, secs_ * 1000); m = np.percentile(e, 80); return x * (m / np.maximum(e, m * db(-24))) ** amount
def dehum(x, base, top, wide=7):
    """a mains hum and all its overtones, out: every notch equally narrow, so what lies between them stays"""
    for f in np.arange(base, top, base): x = signal.filtfilt(*signal.iirnotch(f, f / wide, SR), x)
    return x
def roll(x, s): return np.roll(x, int(s * SR), 1)
def tame(x, ratio=0.5, over=9):
    """single peaks that stick out of a loop pushed back in"""
    e = env(np.concatenate([x[:, -SR:], x, x[:, :SR]], 1), 12)[SR:-SR]; m = np.median(e) * db(over); return x * np.where(e > m, (m / np.maximum(e, 1e-12)) ** ratio, 1)
def lp(x):
    """a finished loop: turned round so that it comes round at its calmest place"""
    n = x.shape[1]; e = signal.fftconvolve(np.concatenate([(x ** 2).mean(0)] * 2), np.ones(SR // 2) / (SR // 2), "same")[n // 2:n // 2 + n]; return np.roll(x, -((int(e.argmin()) + n // 2) % n), 1) * (0.7 / peak(x))
def note(k, midi, base, length=0.35, half=0.06): return decay(short(varispeed(g(k), midi - base), length, length * 0.6), half)

# ---- the buttons ----------------------------------------------------------------------------------
TAPS = [("tap2", .585), ("tap3", .84), ("tap4", 1.06), ("tap2", 1.03), ("tap3", 1.225)]
@recipe
def click():
    for i, ((k, t), v) in enumerate(zip(TAPS, (3, 4, 2, 5, 3.4))): put("click", i, tidy(decay(hit(varispeed(g(k), v), t / 2 ** (v / 12), .07, .04), .03)), k, why="a knuckle on a cigar box, one tap, a little smaller")
@recipe
def hover():
    for i, ((k, t), v) in enumerate(zip([("tap3", .375), ("tap3", .59), ("tap4", .585), ("tap2", .82), ("tap4", .82)], (7, 8, 6.5, 9, 7.5))):
        x = hit(varispeed(g(k), v), t / 2 ** (v / 12), .05, .03); put("hover", i, tidy(fade(eq(x, highs=2600), .003, .02)), k, why="the same box, barely touched")
@recipe
def deal():
    for i, (k, t, v, lead) in enumerate([("deal1", .39, -1, .05), ("deal2", .385, -2, .06), ("deal3", .475, -1.5, .045), ("deal4", .29, -1.5, .055), ("deal3", .475, -3, .07)]):
        x = varispeed(g(k), v); r = 2 ** (v / 12); h = t / r; a = cut(x, h - lead, h - .012); b = short(cut(x, h - .012), .13, .08)
        y = np.concatenate([fade(a * db(13), .004, .001), b], 1); w = hit(varispeed(g("tap2"), -5 - i % 3), .585 * 2 ** ((5 + i % 3) / 12), .1, .07)
        put("deal", i, tidy(mix((y, 0, 0), (w, lead - .004, -5 if i == 2 else -9)), -42), k, "tap2", why="a card flicked down, a breath of wood under it")
@recipe
def pick():
    for i, (k, t, w) in enumerate([("pick1", .375, "tap2"), ("pick2", .2, "tap3"), ("pick3", .275, "tap4"), ("pick4", .295, "tap1")]):
        s = cut(g(k), t - .012, t + .3); tt = {"tap2": .585, "tap3": .84, "tap4": 1.06, "tap1": .735}[w]; v = -8 - i % 2
        put("pick", i, tidy(short(mix((varispeed(s, -2), 0, 0), (hit(varispeed(g(w), v), tt * 2 ** (-v / 12), .22, .15), .01, -2)), .3, .16)), k, w, why="a slap over a low knock of the same box")
@recipe
def deny():
    for i, (k, a, b) in enumerate([("deny1", .02, .265), ("deny2", .05, .27), ("deny4", .1, .37)]):
        put("deny", i, tidy(mix((hit(g(k), a, .15, .1), 0, -1), (varispeed(hit(g(k), b, .16, .11), -3), .165, 0)), -40), k, why="nuh-uh: the second knock lower")
@recipe
def tally():
    for i, (k, t, v) in enumerate([("tally1", .2, -7), ("tally2", .235, -6), ("tally4", .2, -8), ("tally2", .17, -7), ("tally1", .2, -4)]):
        x = hit(varispeed(g(k), v), t * 2 ** (-v / 12), .055, .035); put("tally", i, tidy(eq(x, lows=300, highs=8500, bell=[(4500, -4, .7)])), k, why="one tooth of the ratchet")
@recipe
def stamp():
    for i, (k, t) in enumerate([("stamp1", .02), ("stamp2", .003), ("stamp3", .01), ("stamp4", .24)]):
        x = short(cut(g(k), max(0, t - .02)) if k == "stamp1" else at(g(k), t), .36, .25); src = [k]
        if k == "stamp4": x = mix((x, 0, -3), (varispeed(at(g("stamp1"), .02), -4), .012, 0)); src += ["stamp1"]      # alone it was a knock, not a stamp
        put("stamp", i, tidy(decay(short(x, .36, .25), .12)), *src, why="ka-thunk")
@recipe
def open():
    for i, (k, a, b) in enumerate([("open1", .08, .58), ("open3", .07, .58), ("open2", .1, .6)]):
        x = ramp(warp(eq(cut(g(k), a, b), lows=120, highs=5000), 2, 7), 0, 0, -6); s = secs(x); w, t = [("tap2", .82), ("tap3", .84), ("tap4", .82)][i]
        x = x[:, int(.03 * SR):]; s = secs(x); put("open", i, tidy(mix((fade(x, .006, .05), 0, 0), (hit(varispeed(g(w), -7), t * 2 ** (7 / 12), .1, .07), s - .06, -2)), -38), k, w, why="wood on wood, and it stops")
@recipe
def close():
    for i, (k, t) in enumerate([("close1", .285), ("close3", .385), ("close4", .29)]):
        x = g(k); a = fade(cut(x, t - .15, t - .004) * db(16), .006, .003); b = short(cut(x, t - .004), .2, .14); y = np.concatenate([warp(a, 0, 4), b], 1); w, tt = [("tap2", .585), ("tap3", .84), ("tap4", 1.06)][i]
        put("close", i, tidy(mix((y, 0, 0), (hit(varispeed(g(w), -9), tt * 2 ** (9 / 12), .14, .1), secs(warp(a, 0, 4)) - .002, -5)), -38), k, w, why="slides home, soft knock")
@recipe
def radio_on():
    for i, (k, c, b, v) in enumerate([("sql1", .47, .59, 0), ("sql3", .32, .525, -1), ("sql2", .78, .26, 1), ("sql4", .96, .64, 0)]):
        ck = hit(varispeed(g(k), v), c / 2 ** (v / 12), .03, .02); s = fade(cut(g(k), b, b + .13), .002, .06)
        put("radio_on", i, tidy(eq(mix((ck, 0, 0), (varispeed(s, -3), .028, -1)), lows=250, highs=6000), -40), k, why="the key goes down, the line crunches open")
@recipe
def radio_off():
    for i, (k, c, b, v) in enumerate([("sql2", .78, .3, -3), ("sql1", .99, .62, -4), ("sql4", .96, .65, -2), ("sql3", .89, .57, -5)]):
        ck = hit(varispeed(g(k), v), c / 2 ** (v / 12), .03, .02); s = ramp(fade(cut(g(k), b, b + .2), .002, .12), 0, -10, -26)
        put("radio_off", i, tidy(eq(mix((ck, 0, 0), (varispeed(s, -2), .02, -5)), lows=250, highs=5500), -42), k, why="click, and the hiss lets go")
@recipe
def flashlight():
    for i, (k, t, v) in enumerate([("flash1", .245, -3), ("flash2", .195, -4), ("flash4", .125, -2)]): put("flashlight", i, tidy(eq(short(cut(varispeed(g(k), v), t * 2 ** (-v / 12) - .025), .12, .06), bell=[(4500, -4, 1)])), k, why="a chunky slide switch")

# ---- the treasure -----------------------------------------------------------------------------------
B = {"runup2": 83.25, "runup1": 83.25, "runup4": 83.25}
@recipe
def coin():
    for i, (a, b, v) in enumerate([("coinC1", "coinC2", 0), ("coinC2", "coinC3", 1), ("coinC3", "coinC4", -1), ("coinC4", "coinC1", 0), ("coinC1", "coinC3", 0), ("coinC2", "coinC4", -2)]):
        x, y = trim(g(a), -30), trim(g(b), -30); put("coin", i, tidy(decay(eq(short(mix((varispeed(x, v - 15), 0, 0), (varispeed(y, v - 12), .04, -4), (note("runup1", 88 + v, 83.25, .3, .07), .04, -8)), .32, .2), highs=6500, bell=[(3500, -5, .7)]), .08)), a, b, "runup1", why="one coin lands on another, a bell inside it")
def climb(midis, step, k="runup2", length=.3, half=.07, swell=(-10, 0)):
    p = [(note(k, m, B[k], length, half), sum(step * (0.93 ** j) for j in range(i)), float(np.interp(i, [0, len(midis) - 1], swell))) for i, m in enumerate(midis)]; return mix(*p)
@recipe
def chest():
    for i, (l, lt, c, ca, cb, v, m) in enumerate([("chest1", 1.22, "creak3", .3, 1.0, 0, (76, 79, 81, 84, 86, 88, 91, 93, 95)), ("chest2", 1.09, "creak2", .32, 1.15, 1, (74, 76, 79, 81, 83, 86, 88, 91, 93, 95)), ("chest3", 1.15, "creak1", .33, 1.25, -1, (76, 81, 83, 84, 88, 91, 93, 95))]):
        cr = ramp(warp(cut(g(c), ca, cb), v, v + 3, v + 7), -4, 0, -8); s = climb(m, .085); la = hit(g(l), lt, .16, .11); gl = ramp(warp(cut(g(f"bead{i + 1}"), .15, .75), -9, -6, -1), -8, 0, -3); u = climb([n + 12 for n in m[1:]], .085, length=.16, half=.03)
        put("chest", i, tidy(mix((la, 0, 0), (fade(cr, .02, .2), .13, -3), (s, .72, -5), (note("runup2", m[-1], 83.25, .55, .13), .72 + sum(.085 * .93 ** j for j in range(len(m) - 1)), -8), (u, .765, -15), (fade(gl, .05, .1), .7, -13)), -44, .05), l, c, "runup2", f"bead{i + 1}", why="latch, creak, and glass climbing to the leading note: it waits for chestpop")
@recipe
def chestpop():
    for i, (k, t, v, m) in enumerate([("cpop1", .018, 0, (96, 91, 88, 100, 84, 96, 103)), ("cpop2", .02, 9, (91, 96, 100, 88, 103, 96, 84)), ("cpop3", .02, 7, (100, 96, 91, 103, 88, 84, 96))]):
        c = hit(varispeed(g(k), v), t, .16, .11); p = [(note("runup2" if j % 2 else "runup1", n, 83.25, .42, .09), .045 + .043 * j + .012 * ((j * 7 + i) % 3), -5 - 1.2 * j) for j, n in enumerate(m)]
        b = varispeed(cut(g(f"bead{i + 1}"), .18, .72), -5); put("chestpop", i, tidy(short(mix((c, 0, 0), *p, (fade(b, .02, .2), .07, -15)), .85, .4), -44), k, "runup1", "runup2", f"bead{i + 1}", why="cork, then C major in a handful of glass")
@recipe
def munch():
    for i, (k, a, b, s, sa, sb) in enumerate([("crun1", 0, .5, "munch1", .665, .86), ("crun2", 0, .45, "munch3", .755, .95), ("crun1", 0, .5, "munch3", .755, .95), ("crun3", .064, .52, "munch1", .665, .86)]):
        c = fade(cut(g(k), a, b), .001, .06)
        if i == 2: c = varispeed(mix((fade(cut(g(k), .145, .28), .002, .02), 0, 0), (fade(cut(g("crun2"), .235, .36), .002, .02), .15, 0), (fade(cut(g(k), 0, .13), .001, .03), .3, 0)), -2)      # the same mouth, other bites
        put("munch", i, tidy(eq(mix((c, 0, 0), (warp(cut(g(s), sa, sb), -2, 4), secs(c) + .04, -3)), bell=[(5000, -4, .8)]), -40), k, *(["crun2"] if i == 2 else []), s, why="crunch crunch crunch, gulp")
@recipe
def shrine():
    for i, (k, a, base, to) in enumerate([("shrine1", .31, 61.2, 60), ("shrine3", 0, 61.1, 60)]):
        put("shrine", i, tidy(fade(short(varispeed(cut(g(k), a), to - base), 3.3, 1.6), .002, .3), -54, .2), k, root=to, why="one bowl, tuned to C")
@recipe
def teleport():
    for i, (k, a, b, m) in enumerate([("tele2", .38, 1.75, (72, 79, 84, 88)), ("tele4", .3, 1.6, (72, 76, 84, 91))]):
        x = warp(cut(g(k), a, b), -4, 0, 5); s = secs(x); p = [(note("runup2", n, 83.25, .9, .22), s - .42 + .05 * j, -9) for j, n in enumerate(m)]
        put("teleport", i, tidy(mix((fade(x, .02, .3), 0, 0), *p), -44, .1), k, "runup2", why="a whirl that climbs, and glass where it opens", slow=True)

# ---- the creatures ----------------------------------------------------------------------------------
@recipe
def whine():
    for i, (k, a, b, c) in enumerate([("siren1", .02, 1.01, (-12, -2, 7)), ("siren4", .04, .75, (-13, -6, 3)), ("siren3", .02, .72, (-14, -5, 3))]):
        x = warp(cut(g(k), a, b), *c); put("whine", i, tidy(fade(ramp(x, -5, 0, 0), .003, .05)), k, why="winds up from the cellar to the roof")
@recipe
def chomp():
    for i, (k, t, k2, t2, u, ua, ub) in enumerate([("chomp4", .243, "chomp2", .752, "chomp1", .775, 1.03), ("chomp1", .002, "chomp4", .243, "chomp3", .7, .97), ("chomp2", .752, "chomp3", .002, "chomp4", .71, .96)]):
        w = varispeed(g("tap1"), -10); wt = .735 * 2 ** (10 / 12); s1 = mix((hit(g(k), t, .14, .1), 0, 0), (hit(w, wt, .14, .1), 0, -1)); s2 = mix((hit(g(k2), t2, .16, .1), 0, 0), (hit(varispeed(w, -2), wt * 2 ** (2 / 12), .16, .1), 0, -1))
        put("chomp", i, tidy(mix((s1, 0, 0), (s2, .225, 1), (cut(g(u), ua, ub), .47, -4 if i < 2 else -6)), -40), k, k2, u, "tap1", why="clack, clack, gulp")
@recipe
def tag():
    for i, (k, a, b, p, p1, p2, v) in enumerate([("tag1", .36, .5, "beepB1", .137, .137, 0), ("tag2", .235, .37, "beepB4", .262, .262, -4), ("tag1", .36, .5, "beepB3", .255, .255, -2)]):
        q = lambda s: fade(varispeed(cut(g(p), p1, p1 + .085), v - 5 + s), .003, .02); put("tag", i, tidy(eq(mix((fade(warp(cut(g(k), a, b), *((-5, -5), (-6, -4), (-3, -10))[i]), .002, .05), 0, 0), *([(fade(varispeed(cut(g("tag1"), .36, .5), -8), .002, .05), .01, -3)] if i == 1 else []), (q(0), .22, (-7, -9, -9)[i]), (q(4), .37, (-6, -8, -8)[i])), highs=(7000, 5500, 5500)[i]), -40), k, *(["tag1"] if i == 1 else []), p, why="squelch, bip, bip")
# a voice that only sags is heard as crying; one that wobbles as it goes is heard as a cartoon.
# take, from, to, semitones, then how the tape speed runs while it flies: a sag, a hop, a wobble
def wob(fall, turns, deep): t = np.linspace(0, 1, 60); return tuple(fall * t + deep * np.minimum(1, t * 4) * np.sin(2 * np.pi * turns * t))
WHEEE = [("whB1", .02, 1.42, 0, -5), ("whC2", .03, 1.5, 0, -4), ("whD1", 0, 1.48, 1, -4), ("whA4", .1, 1.5, 1, wob(-7, 5, 2.2)), ("whB3", .07, 1.2, -1, wob(-8, 3, 3)), ("whC1", .07, 1.5, 3, -5), ("whA2", .13, 1.4, -2, -6),
         ("whC2", .2, 1.6, 6, (0, 2, -3, -10)), ("whC4", .14, 1.36, -2, -3), ("whD4", 0, 1.5, -2, wob(-8, 9, 1.5)), ("whF2", .6, 1.56, 1, wob(-8, 4, 2.6)), ("whB1", .02, 1.2, 0, wob(-8, 2.6, 2.6)), ("whC3", .02, 1.62, 5, -5), ("whD3", 0, 1.5, 4, wob(-9, 8, 1.6))]
@recipe
def wheee():
    n = 0
    for i, (k, a, b, v, f) in enumerate(WHEEE):
        if i in (9, 13): continue                           # shrill: 5 out of 10 in the booth, where the rest had 6 to 9
        x = varispeed(fade(cut(g(k), a, b), .004, .12), v); q = -17 if i % 2 else -14
        if isinstance(f, tuple): x = warp(x, *f); f = 0
        if i == 10: x = ramp(x, *[-2, 0, -20] * 5, -20)      # this one hiccups all the way
        if i == 7: q = -24
        x = eq(away(x, f, q), highs=5500 if i == 11 else 3900 if i in (3, 6, 9, 13) else 7000, bell=[(3400, -6 if i in (2, 3, 6, 9, 13) else -3, .8)])
        put("wheee", n, tidy(short(trim(x, -40), 1.36, .3), -44, .08), k, why="off it goes"); n += 1
@recipe
def tank():
    # the booth heard glass and water in tankB1 with a little of tankB4 under it, and a plank in every other pairing
    for i, (v, w, d, t, top) in enumerate([(-2.5, 0, -5, .001, 5000), (-5.5, -2, -8, .001, 5000), (.8, -1, -9, .006, 3600), (-4, 2.5, -2, .003, 4600), (-8, -5, -4, .002, 6500)]):
        x = mix((short(varispeed(g("tankB1"), v), .3, .22), 0, 0), (eq(short(varispeed(g("tankB4"), w), .28, .2), highs=2500), t, d)); put("tank", i, tidy(decay(eq(x, lows=70, highs=top), (.13, .13, .07, .1, .17)[i]), -42), "tankB1", "tankB4", why="a small hard head on thick glass, water behind it")
@recipe
def roar_worm():
    for i, (k, a, b, v, u, uv) in enumerate([("dworm1", .27, 1.5, (-4, -1, -7), "rworm2", -8), ("rworm2", 0, 1.0, (-4, -2, -7), "rworm4", -9), ("rworm3", .17, 1.36, (-3, 0, -7), "rworm1", -9), ("dworm3", .37, 1.35, (-8, -5, -10), "rworm3", -4)]):
        x = ramp(warp(cut(g(k), a, b), *v), 0, 0, -10); s = secs(x); y = drive(eq(varispeed(cut(g(u), 0, s * .6), uv), lows=45, highs=700), 6)
        put("roar_worm", i, tidy(short(mix((fade(x, .004, .3), 0, 0), (fade(y, .02, .4), .01, (-2, -4, -4, -1)[i])), 1.4, .4), -42, .06), k, u, why="wet throat, a second one an octave down for the belly")
@recipe
def roar_jr():
    for i, (k, a, b, v) in enumerate([("rjr2", 0, 1.0, (0, 5, -1)), ("rjr2", .12, 1.0, (-3, 1, -2, 7, 2, -6)), ("rjr3", .03, .97, (-1, 3, 6, 0)), ("rjr4", .13, .95, (4, 1, 6, 2))]):
        put("roar_jr", i, tidy(fade(ramp(eq(warp(cut(g(k), a, b), *v), highs=5500, bell=[(3500, -3, .8)]), -2, 0, -6), .004, .15), -40, .05), k, why="wants to be a roar")
@recipe
def roar_rover():
    for i, (s, h, a, b, v, low) in enumerate([("servo2", "horn1", .24, .8, (0, 1, -6), 0), ("servo3", "horn3", 0, .7, (-3, -2, -8), 0), ("servo1", "horn2", .19, .75, (-1, -2, -7), 1), ("servo4", "horn4", .08, .6, (-4, -3, -11), 1)]):
        m = ramp(warp(cut(g(s), .02, .95), 0, 7, 3), 0, -2, -12); y = warp(cut(g(h), a, b), *v); y = eq(y, highs=5000, bell=[(3300, -4, .8)]) if low else y; n = 1.0 if low else .88
        parts = [(fade(m, .004, .2), 0, -4), (fade(y, .006, .3 if low else .12), .1, 0)]
        if low: parts += [(fade(eq(drive(warp(cut(g("horn1" if i == 2 else "horn3"), .02, .5), -14, -13, -18), 6), lows=45, highs=900), .01, .2), .1, -5)]      # the chassis under it
        put("roar_rover", i, tidy(short(mix(*parts), min(n, .9), .22), -40, .05), s, h, *(["horn1" if i == 2 else "horn3"] if low else []), why="servo lunges, the horn sags")
@recipe
def roar_judge():
    for i, (k, a, b, v) in enumerate([("rjud1", .19, 1.3, (-1, 0, -5)), ("rjud2", .35, 1.4, (-3, -1, -6)), ("rjud3", .22, 1.35, (0, 2, -4)), ("rjud4", .18, 1.4, (-4, -2, -7))]):
        x = fade(warp(cut(g(k), a, b), *v), .004, .3); m = varispeed(at(g(f"bonki{i + 1}"), (.16, .003, .003, .1)[i]), -7); put("roar_judge", i, tidy(short(mix((x, 0, 0), (m, 0, -9)), 1.4, .4), -42, .06), k, f"bonki{i + 1}", why="iron throat over a struck cauldron")
@recipe
def roar_elite():
    for i, (k, a, b, v, u) in enumerate([("relB1", .31, .97, (-8, -7, -11), "relite4"), ("relB3", .1, .95, (-11, -7, -11), "relite3"), ("relB4", .2, 1.0, (-10, -9, -13), "relite1"), ("relB2", .15, .9, (-8.5, -10, -14), "relite2")]):
        x = warp(cut(g(k), a, b), *v); x = eq(x, highs=5200 if i in (1, 3) else 7000, bell=[(3400, -5, .7)]); s = min(secs(x), 1.0); put("roar_elite", i, tidy(short(mix((fade(x, .006, .2), 0, 0), (fade(cut(g(u), .1, min(1.0, .1 + s)), .01, .4), 0, -11)), 1.0, .3), -40, .05), k, u, why="stretched rubber with a growl inside")

# ---- the bosses ---------------------------------------------------------------------------------------
BON = [("bonkw1", .275), ("bonkw3", .295), ("bonkw2", .4)]
def colossal(i, v=-6, hall="gavB2", sing=(0, 208, 416)):
    """a wooden head the size of a house: the bonk, a duller one an octave under it, the floor, and the hall that heard it"""
    k, t = BON[i]; b = lambda s, n: hit(varispeed(g(k), s), t * 2 ** (-s / 12), n, n * .7)
    y = mix((b(v, 1.0), 0, 0), (b(v - 9, 1.2), .001, 0), (varispeed(g("bonkw4"), -4), .002, 2)); y = drive(eq(y, lows=34, bell=[(170, 4, .8)]), 9)
    c = b(-1, .9); c = np.concatenate([c, np.zeros((2, SR // 2))], 1); c = warp(eq(c, lows=120, highs=3000, bell=[(sing[1], 20, 28), (sing[2], 16, 34)]), 0, -1, -4); y = mix((y, 0, 0), (level(c, loudness(y)), 0, sing[0]))      # it is hollow, and it sings
    return short(mix((y, 0, 0), (eq(varispeed(g(hall), -7), lows=60, highs=3500), .004, -7)), 1.3, .9)
@recipe
def gavel():
    for i, (k, w) in enumerate([("gavB1", 0), ("gavB2", 1), ("gavB4", 2), ("gavB3", 0)]):
        b, t = BON[w]; put("gavel", i, tidy(short(mix((varispeed(g(k), -2), 0, 0), (hit(varispeed(g(b), -3 - i), t * 2 ** ((3 + i) / 12), .4, .3), .001, -2)), .95, .55), -42, .06), k, b, why="hardwood the size of a car, the hall answers")
@recipe
def arrive_worm():
    for i, (q, qb, v, r, ra, rb, c, h) in enumerate([("quake2", 1.32, -7, "rworm3", .17, 1.38, "crun1", "gavB1"), ("quake1", 1.6, -5, "rworm2", 0, 1.4, "crun2", "gavB4")]):
        x = varispeed(cut(g(q), .15, qb), v); low = varispeed(cut(g("aworm2"), .12, 1.24), v); s = secs(x); up = fade(ramp(mix((x, 0, 0), (low, max(0, s - secs(low)), -1)), -16, -7, 0), .3, .05)
        s = secs(up) + .07; brk = drive(mix((varispeed(g(h), -6), 0, 0), (varispeed(g("bonkw4"), -3), .001, 1), (at(g("istep4"), .01), 0, -2), (varispeed(cut(g(c), 0, .5), -13), .004, -5), (eq(cut(g("aworm2"), 1.25, 3.0), lows=120), .02, -8)), 7)
        roar = drive(warp(cut(g(r), ra, rb), -2, 0, -6), 5); under = varispeed(cut(g("dworm1"), .27, 1.2), -9)
        y = tidy(eq(short(mix((up, 0, -4), (short(brk, 1.6, 1.3), s, 2), (fade(roar, .02, .5), s + .2, 2), (fade(eq(under, highs=700), .05, .5), s + .25, -3)), 3.9, .8), lows=38, bell=[(260, -2, .7), (1800, 3, .7)]), -50, .1)
        e = env(y, 30)[SR:int(2.2 * SR)]; j = SR + int(e.argmin()); t = (j + int(np.argmax(np.abs(y).max(0)[j:] > .3))) / SR      # tidy eats the quietest of the rumble, so ask the finished thing: the first loud moment after the hush
        put("arrive_worm", i, y, q, "aworm2", h, "bonkw4", "istep4", c, r, "dworm1", why="it grows under the ground, breaks out, and there it is", hit_at=round(t, 3), slow=True)
@recipe
def arrive_judge():
    for i, (st, to, tt, v, bowl) in enumerate([(("istep2", "istep4", "istep3"), "ajud2", .435, -6, -19), (("istep3", "istep1", "istep2"), "ajud3", .718, -5, -17)]):
        p = []
        for j, k in enumerate(st): p += [(varispeed(cut(g(k), 0, 1.3), -2 - j), .86 * j, -11 + 4 * j), (hit(varispeed(g(f"bonki{j + 1}"), -5), (.16, .003, .003)[j] * 2 ** (5 / 12), .8, .6), .86 * j, -16 + 4 * j)]
        t = 2.5; toll = mix((varispeed(at(g(to), tt), v), 0, 0), (varispeed(cut(g("shrine3"), 0), bowl), .002, -2), (varispeed(at(g("bonki3"), .003), -9), 0, -3), (varispeed(g("istep4"), -5), 0, -3))
        put("arrive_judge", i, tidy(short(mix(*p, (drive(toll, 5), t, 4)), 4.0, 1.3), -52, .1), *st, to, "shrine3", "bonki1", "bonki2", "bonki3", why="three iron steps, each nearer, and the bell", hit_at=t, slow=True)
def balloon(i, belly, n=1.52):
    """a balloon as long as a street, let go of: a slack neck that flaps, swooping about, with the worm's own wet breath inside it"""
    (k, a, b), (k2, a2, b2) = ((("rasp2", 7.1, 8.4), ("rasp4", 6.87, 8.17)), (("rasp3", 3.47, 4.7), ("rasp2", 7.1, 8.4)))[i]
    swoop = ((-7, 2, -7, 3, -8, 1, -9, -2, -10), (-4, -9, 2, -6, -9, 3, -7, 0, -10))[i]
    f = lambda k, a, b, d: warp(cut(g(k), a, b), *[c + d for c in swoop])      # tape speed only: a stretch would blur the flapping, and the flapping is the joke
    neck = steady(f(k, a, b, 0)); low = eq(steady(f(k2, a2, b2, -7)), highs=900); belly = tempo(belly, secs(belly) / n); m = int((n + .02) * SR)
    x = mix((neck[:, :m], 0, 0), (low[:, :m], .004, -9), (eq(belly, lows=110, highs=4500), 0, -10)); x = steady(eq(x, lows=80, bell=[(700, 3, .8), (3300, -3, .8)]), .6, .15)
    return fade(x[:, :int((n + .02) * SR)], .005, .1)
def unwound(i, n=1.5):
    """a clockwork coming apart in the air: the ratchet races and runs down, and one spring after another gets out"""
    k, a, b, v = (("djud2", .02, 1.12, (3, 5, 1, -2, -6)), ("djud4", .03, .9, (4, 1, 3, -3, -7)))[i]; x = warp(cut(g(k), a, b), *v); x = steady(tempo(x, secs(x) / n), .7, .12)
    q = []; sp = (("boing1", .21, 5), ("boing4", .26, 1), ("boing3", 0, 4), ("boing1", .21, -3), ("boing4", .26, -5)); at_ = ((.0, .3, .56, .86, 1.12), (.08, .33, .66, .9, 1.18))[i]
    for j, t in enumerate(at_): y, o, s = sp[(j + 2 * i) % 5]; q.append((eq(short(varispeed(cut(g(y), o), s - 2 * i), .42, .3), lows=160), t, 1 - .5 * (j % 2)))
    tw = varispeed(cut(g("ruler1"), .26, 1.2), 4); q.append((eq(short(tw, .8, .5), lows=120), .62, -5))
    x = mix((eq(x, lows=90, highs=6500, bell=[(3300, -4, .8)]), 0, 0), *q); x = steady(x, .6, .12); return fade(x[:, :int((n + .08) * SR)], .003, .16)
@recipe
def down_worm():
    for i, (k, a, b, v, h) in enumerate([("dworm3", .37, 1.5, (-4, -1, -5, -2, -6), "gavB2"), ("dworm1", .27, 1.5, (-5, -2, -3, -7, -5), "gavB1")]):
        x = balloon(i, steady(warp(cut(g(k), a, b), *v))); t = 1.95; put("down_worm", i, tidy(short(mix((x, 0, -5), (colossal(i, hall=h), t, 4)), 3.2, .6), -50, .08), k, *(("rasp2", "rasp4"), ("rasp3", "rasp2"))[i], BON[i][0], "bonkw4", h, why="somebody has let go of the neck of him: round the room and out ... and the head hits the floor", hit_at=t)
@recipe
def down_judge():
    for i, (m, mt, h) in enumerate([("bonki4", .1, "gavB4"), ("bonki2", .003, "gavB2")]):
        x = unwound(i); t = 1.95; snaps = [(hit(varispeed(g(f"bonki{1 + (j + i) % 3}"), 7 - 4 * j), (.16, .003, .003)[(j + i) % 3] * 2 ** (-(7 - 4 * j) / 12), .22, .18), (0, .2, .5, .95)[j], -9) for j in range(4)]
        y = colossal(1 - i, -5, h, (-4, 233, 466)); L_ = loudness(y); foot = short(eq(varispeed(at(g("istep4"), .01), -4), highs=260), .6, .45)      # the listener: "a bit thin, lacks weight", so there is an iron foot under it
        iron = drive(mix((y, 0, 0), (level(varispeed(at(g(m), mt), -3), L_), .001, -2), (level(eq(varispeed(at(g("ajud2"), .435), -5), lows=150, bell=[(1500, 4, .6)]), L_), .002, -4), (level(foot, L_), 0, -5)), 2)
        put("down_judge", i, tidy(short(mix((x, 0, -4), *snaps, (iron, t, 4)), 3.2, .6), -50, .08), ("djud2", "djud4")[i], "boing1", "boing3", "boing4", "ruler1", m, "bonki1", "bonki2", "bonki3", BON[1 - i][0], "bonkw4", "ajud2", "istep4", h, why="a clockwork comes apart in the air, spring by spring ... iron bonk", hit_at=t)
@recipe
def staticrise():
    for i, (k, b, r, ra, rb, u, ua) in enumerate([("srise1", 3.4, "riser3", .15, 2.4, "hrad3", 3.0), ("srise2", 3.4, "riser4", 1.0, 2.75, "hrad4", 6.0)]):
        x = warp(cut(g(k), .1, b - .03), -2, -2, 0, 5); s = secs(x); z = np.zeros_like(x); z += ramp(level(x), -16, -9, 0)
        for y, d in ((warp(cut(g(r), ra, rb), 0, 0, 7), (-22, -10, 0)), (warp(cut(g(u), ua, ua + 3.6), -1, 1, 6), (-14, -8, 0)), (warp(cut(g("hrad1"), 3.8 + 4 * i, 7.0 + 4 * i), 4, 5, 9), (-18, -12, -3))):
            w = ramp(level(eq(y, lows=200)), *d); n = min(w.shape[1], z.shape[1]); z[:, -n:] += fade(w[:, -n:], .3, .001)
        y = tidy(fade(z, .15, .008), -60, .006); put("staticrise", i, y, k, r, u, "hrad1", why="every radio in the world, coming at you, and nothing", slow=True, stops_at=round(secs(y), 3))
@recipe
def rewind():
    for i, (k, a, b, v, f, ft) in enumerate([("rew2", .17, 1.98, (-5, 0, 4), "flash1", .245), ("rew3", .205, 1.55, (-5, 1, 3), "flash2", .195)]):
        x = fade(warp(cut(g(k), a, b), *v), .003, .02); s = secs(x); reel = ramp(warp(cut(g("servo2"), .05, .95), -8, -6, 0), -4, 0, 0); reel = fade(tempo(reel, secs(reel) / s), .05, .02); ck = short(cut(varispeed(g(f), -5), ft * 2 ** (5 / 12) - .03), .16, .09)
        put("rewind", i, tidy(eq(mix((x, 0, 0), (eq(reel, highs=2500), 0, -13), (ck, s - .01, -4)), highs=9000, bell=[(4500, -5, .8)]), -42), k, "servo2", f, why="the tape runs back, voices and all, and clunks to a stop")
@recipe
def heart():
    for i, (k, t, v) in enumerate([("hrtB2", .03, 3), ("hrtB1", .08, 2), ("hrtB3", .02, -1), ("hrtB3", .34, 0)]):
        x = short(cut(varispeed(g(k), v), max(0, t * 2 ** (-v / 12) - .035)), .22, .13); x = drive(eq(x, lows=32), 6); put("heart", i, tidy(eq(x, highs=(420, 420, 260, 240)[i]), -34, .04) * (1 if i < 2 else .7), k, why="lub" if i < 2 else "dub")

# ---- the air ------------------------------------------------------------------------------------------
@recipe
def hold_radio():
    w = lambda *c: eq(fade(warp(cut(g("siren3"), .3, 1.0), *c), .4, .6), highs=3000)      # heterodynes: a whistle that slides as the dial drifts
    bed = eq(rnd((g("hrad1"), 0, 0), (roll(g("hrad3"), 6.5), 0, -4), (g("hrad2"), 0, -7), secs_=14), lows=180, highs=3200)
    x = rnd((even(bed, .6, .8), 0, 0), (w(-14, -16, -9, -12), 1.2, -15), (w(-4, -2, -11), 8.4, -17), (w(-20, -13, -15), 11.2, -16), secs_=14); put("hold_radio", 0, lp(tame(x, .75, 4)), "hrad1", "hrad2", "hrad3", "siren3", loop=True, why="between stations")
def air(k, t0, n, f, shape, seed=0):
    """a breath made of recorded wind: n seconds of it, pressed flat, through a throat (its three resonances), swelling as `shape` says"""
    w = cut(eq(even(g(k), .9, .4), lows=200), t0, t0 + n); w = mix(*[(level(eq(w, lows=q / 1.35, highs=q * 1.35)), 0, d) for q, d in f]); m = w.shape[1]
    return w * np.interp(np.linspace(0, 1, m), np.linspace(0, 1, len(shape)), shape) ** 1.6
@recipe
def hold_breath():
    p = [(eq(dehum(gen(T["airm4"]), 120, 1000)[:, :8 * SR], lows=300, highs=2600), 0, -26)]
    def real(k, a, z, v, h, t): x = eq(varispeed(cut(g(k), a, z), v), lows=350, highs=3400); return fade(ramp(steady(x, .55, .12), -3, 0, 0, -4, -9), h, t)      # no gasp at the front of it: he is holding it down
    INS = (("breA1", .5, 1.5), ("brea3", 1.0, 2.0), ("breA1", 3.78, 4.6), ("brea3", 6.35, 7.35)); OUTS = (("breA1", 2.6, 3.5), ("brea2", 1.4, 2.4), ("breA1", 4.92, 5.85), ("brea2", 4.35, 5.35))
    for j in range(4):
        t = .15 + 2 * j + (0, .05, -.04, .02)[j]; i = air("aira3", 2 + 3 * j, .85, ((900, -5), (1900, 0), (3400, -7)), (0, .35, .75, 1, .8, .25, 0)); o = air("aira3", 14 + 3 * j, 1.05, ((520, -2), (1150, 0), (2500, -11)), (0, .8, 1, .75, .5, .3, .15, .05, 0))
        p += [(real(*INS[j], 1, .2, .25), t, -4), (i, t, -13), (real(*OUTS[j], -1.5, .1, .45), t + .95, 0), (o, t + .95, -11)]
    put("hold_breath", 0, lp(tame(eq(rnd(*p, secs_=8), bell=[(950, 3, 1.4)]), .6, 9)), "breA1", "brea2", "brea3", "aira3", "airm4", loop=True, why="small careful breaths, trying to be quiet, and a glass bowl over his head")
@recipe
def air_title():
    f = tame(eq(g("airt2"), lows=90, highs=1500, bell=[(105, -7, .8)]), .8, 1); r = np.random.default_rng(7); p = []; t = 0
    for j in range(64):      # the tank: little gulps of air coming up, in handfuls
        t += r.exponential(.3) + (r.uniform(.6, 1.6) if j % 7 == 6 else 0); q = r.uniform(3, 13); k, a, z = (("munch1", .665, .8), ("munch3", .755, .88), ("munch4", .755, .88))[j % 3]
        p.append((fade(eq(warp(cut(g(k), a, z), q, q + 6), lows=250, highs=1500), .008, .05), t % 30, r.uniform(-25, -15)))
    tick = rnd((eq(g("airt2"), lows=1200, highs=3500), 0, 0), secs_=30)
    put("air_title", 0, lp(tame(rnd((f, 0, 0), (tick, 0, -19), *p, secs_=30), .4, 9)), "airt2", "munch1", "munch3", "munch4", loop=True, why="a kitchen a very long way away: the fridge, the tank, the clock")
@recipe
def air_moon():
    b = lambda s: eq(varispeed(fade(cut(g("beepB4"), .262, .36), .01, .05), s), lows=300, highs=1500); f = eq(g("airm2"), lows=240, highs=2400, bell=[(420, -5, 1)])
    put("air_moon", 0, lp(rnd((f, 0, 0), (b(-10), 7.3, 6), (b(-10), 7.66, 2), (b(-13), 21.9, 4), (b(-13), 22.3, -1), secs_=30)), "airm2", "beepB4", loop=True, why="a small fan, and somebody's bleep a long way off")
@recipe
def air_mars():
    x = rnd((even(eq(g("aira3"), lows=60), .5, 3), 0, 0), (eq(cut(g("iron1"), 0, 6), lows=150, highs=4000), 4, -1), (eq(cut(g("iron3"), 0, 6), lows=150, highs=3200), 13, -4), (eq(cut(varispeed(g("iron1"), -3), 0, 7), lows=150, highs=2600), 21.5, -5), secs_=30); put("air_mars", 0, lp(tame(x, .4, 9)), "aira3", "iron1", "iron3", loop=True, why="wind, sand, a loose sheet of iron")
@recipe
def air_dark():
    d = fade(varispeed(g("dron1"), -12), 2, 4); x = rnd((even(rnd((d, 0, 0), secs_=30), .6, 3), 0, -8), (tame(g("aird1"), .5, 14), 0, 0), (tame(g("aird3"), .5, 12), 14.5, -6), secs_=30); put("air_dark", 0, lp(x), "dron1", "aird1", "aird3", loop=True, why="one drip, a breath, small things talking")
def horde(name, ks, why, crowd=1, over=None, also=(), hum=0, **q):
    g = (lambda k: dehum(gen(T[k]), hum, 3300)) if hum else globals()["g"]
    x = rnd(*([over] if over else []), *[(roll(varispeed(even(g(k), .7, .6), (0, 2.5, -2)[c]), 3.7 * j + 5.3 * c), 0, -1.5 * j - c) for c in range(crowd) for j, k in enumerate(ks)], secs_=16); x = tame(even(eq(x, **q), .8, .5), .6, 6)
    x = min((roll(x, .53 * j) for j in range(30)), key=seam); put(name, 0, x * (.7 / peak(x)), *ks, *also, loop=True, why=why)
@recipe
def murmur_moon():
    r = np.random.default_rng(9); q = []; k = ("sql1", "sql2", "sql3", "sql4")
    for t in np.arange(0, 16, .11):
        y = g(k[int(r.integers(4))]); o = max(0, onset(y) or 0); n = r.uniform(.09, .2); v = r.uniform(-3, 7); q.append((fade(warp(cut(y, o + r.uniform(0, .12), o + .3), v, v + r.uniform(-3, 3)), .008, .05)[:, :int(n * SR)], t + r.uniform(0, .1), r.uniform(-13, -4)))
    q = [(fade(x, .008, .04), t, d) for x, t, d in q if peak(x) > 1e-4]; horde("murmur_moon", ("murm2", "murm1", "murm3"), "rubber throats, dozens, and every one of them squeaks", crowd=3, over=(even(level(rnd(*q, secs_=16)), .6, .5), 0, 5), also=k, lows=350, highs=5000)
@recipe
def murmur_mars(): horde("murmur_mars", ("mura2", "mura3", "mura4"), "shells and dry feet", hum=200, lows=600, highs=9500, bell=[(6000, -7, .5)])
@recipe
def murmur_dark(): horde("murmur_dark", ("murE1", "murE1", "murE1"), "dry whispers and ticking jaws, all round you", crowd=2, lows=700, highs=9000)

for n, f in ALL.items():
    if not ONLY or n in ONLY: f()
if not ONLY: L.done()
