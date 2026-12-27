"""Lane FIGHT: cuts every recording of the lane from gen/ to out/. Run: venv/bin/python cut/fight.py [name ...]"""
import sys, os; sys.path.insert(0, os.environ.get("KIT", os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
from kit import *
ONLY = set(sys.argv[1:])
class Shelf(Lane):
    def put(self, name, *a, **k):
        if not ONLY or name in ONLY: super().put(name, *a, **k)
    def done(self):
        if not ONLY: super().done()
L = Shelf("fight")

# ---- the bench ----
_gen = gen
def gen(g, wide=False):
    """a take in mono, from its better channel: half of them come with the two sides out of phase, and a blow is one point in space"""
    x = _gen(g); c = x[int((x[1] ** 2).sum() > (x[0] ** 2).sum())]; return x if wide else np.stack([c, c])
def hitp(g, t=0.0, n=0.3, tail=None, lows=60, floor=-24, st=0):
    """one event out of a take: the thing that starts near t seconds, n seconds of it, starting on its own attack"""
    x = eq(gen(g), lows=lows); x = cut(x, max(0, t - 0.03), t + n + 0.4); o = onset(x[:, :int(min(n, .25) * SR) + int(.05 * SR)], floor)
    x = cut(x, max(0, o - 0.0015)); x = varispeed(x, st) if st else x; return fade(short(x, n, tail), head=0.0012)
def bend(x, a, b=0.0, over=0.2):
    """tape speed that glides from a semitones to b semitones over `over` seconds"""
    n = x.shape[1]; t = np.arange(int(n * 1.5)) / SR; s = b + (a - b) * np.exp(-3 * t / over); pos = np.concatenate([[0], np.cumsum(2 ** (s / 12))])[:-1]; pos = pos[pos < n - 1]
    return np.stack([np.interp(pos, np.arange(n), c) for c in x])
def damp(x, half, tail=0.03, highs=None): return tidy(decay(eq(x, highs=highs), half), tail=tail)

def lift(x, by=.5, win=.02, floor=-34):
    """the quiet part of a take brought up towards its loud part: by = 0 leaves it alone, 1 makes it level. What makes a splat a splat comes after the slap"""
    e = env(x, win * 1000); top = max(e.max(), 1e-9); g = (np.maximum(e / top, db(floor))) ** -by; gate = np.clip((20 * np.log10(np.maximum(e / top, 1e-6)) - floor + 6) / 6, 0, 1); return x * g * gate

BOX, BLOCK = ["a8xNaQQGzJWOsuX4loIO", "wiE5M2bJej0YYp7eGhMb", "1nuqSxQNHKjE6QuZyZn4", "cy5rZsD8gczSEeMPNLug"], [("TCp5KNgzViWmzM4pj4yf", .91), ("g3JeccGoszzcAp51ayhQ", 1.98), ("TCp5KNgzViWmzM4pj4yf", 2.09), ("nQEoWWoKMIEf5jTM1FNH", 3.77), ("g3JeccGoszzcAp51ayhQ", 3.01), ("TCp5KNgzViWmzM4pj4yf", 3.86), ("2CvL4lyeJnQqECuk2XCS", 3.89), ("g3JeccGoszzcAp51ayhQ", 1.50)]
BOXT = [.06, .18, .13, 0]
def knock(i, n=.12, st=0): g, t = BLOCK[i % 8]; return hitp(g, t, n, st=st, lows=120, floor=-11)
def box(i, n=.14, st=0): return hitp(BOX[i % 4], BOXT[i % 4], n, st=st, lows=80, floor=-11)
CR, NG = "cRM9ch1OXGT7bNQKIrO4", "ngR7vG5yTxbfFGTTrk7x"
COCO = [("vl2c4IhC9Moohqc9lxPK", .46), ("YiKk1K6XMKWiFqc8S2cu", .24), ("ryBAR40WCUZIa7afAPWD", 0)]
PAN = [("OERwEpnk3ud3BDmRFE85", .18), ("GyBjAd0zdb6LXhh08L3w", .20), ("dPG9Mtd5nl9MufLMZOj9", .24), ("WCqJSQAWz3YRkBNbjki1", .56)]

# ---- what you hit with is WOOD ----
def hit():
    for i, (b, s, sb) in enumerate([(0, 0, 0), (1, -1, 1), (2, 1, -1), (3, -2, 0), (2, -1, 2), (1, 1, -2), (0, -3, 2), (3, 0, -1)]):
        x = mix((knock(i, .1, s), 0, -4), (box(b, .13, sb), 0.001, 0)); L.put("hit", i, damp(x, .03, .03, 5200), ids=[BLOCK[i][0], BOX[b]], why="woodblock attack over a knuckle on a box")
def bonkbody(i, n=.4, st=0):
    if i == 0: return hitp(NG, 0, n, st=st, floor=-11)
    g, t = COCO[i - 1]; return hitp(g, t, n, st=st, floor=-11)
def bonk():
    for i, (b, s, a, half) in enumerate([(0, 0, 0, .11), (1, 0, 1, .09), (0, -2, 2, .11), (2, 0, 0, .09), (0, 1.5, 3, .10)]):
        at = varispeed(hitp(CR, 0, .2, floor=-11), [0, -2, -3, 1, -1][i]); x = mix((at, 0, -5), (bend(bonkbody(b, .42, s), 2.2, -1, .18), .002, 0))
        L.put("bonk", i, short(damp(x, half, .1, 7000), .38, .15), ids=[CR, NG if b == 0 else COCO[b - 1][0]], why="dry attack over a hollow that falls")
def crit():
    for i, (p, sp, b, sb) in enumerate([(0, 2, 0, -3), (1, -2, 0, -2), (2, 0, 1, 0), (3, 0, 0, 1.5), (1, 2, 1, 2), (0, 3, 1, -2)]):
        x = mix((bend(bonkbody(b, .42, sb), 2, -.5, .16), 0, -3), (hitp(CR, 0, .15, floor=-11), 0, -6), (decay(hitp(*PAN[p], .45, st=sp + 3, lows=500, floor=-11), .15), .012, [2, 2, 2, 3, 2, 2][i]))
        L.put("crit", i, short(damp(x, .16, .1, 7000), .45, .22), ids=[NG if b == 0 else COCO[b - 1][0], CR, PAN[p][0]], why="the bonk with a damped pan behind it")
DUCK = [("J4WsQ3Yz9gC39oNZkMnf", .69), ("vW8zIUF9IO84aIerKfZG", 4.04), ("mNxQy1cIdwjk0HyUVFSY", 2.07)]
CORK = [("rD8EeQ0eQyyJ4ZpVklb8", 1.18), ("7pNMhbjjawiM29PUB1Um", .66), ("m44qwbgL9YuoITDQRG3z", .10), ("jyZ0ZucWlmqHZ0As5Jj9", .40)]
SPR = [("nssno2ryLKV0NXfnfhjA", .22), ("TUlHD8LyKJHHTS7d6QOc", .24), ("dANasAqBOJCMjV3ZyuDM", 0), ("bc0t7QW3w6BohNl9gtfc", .27)]
HOL = [("QPnLj1eUQhYdKhjsOEFg", 2.15), ("gYZ9TDnQm4SbdBLsHwiv", 2.14), ("aYlPnNwkEkplnvQ4OE0v", .30), ("edUQqp6cIt5yx1s8ovMG", .43)]
def pop(p, n, st, up, over, lows=260, highs=9000, floor=-14):
    """a pop that goes UP: that is what makes a pop a pop and not a knock"""
    return bend(eq(hitp(p[0], p[1], n, st=0, lows=lows, floor=floor), highs=highs), st - up * .4, st + up * .6, over)
def kill():
    A, B, C, D, E = CORK[0], CORK[2], CORK[3], HOL[2], HOL[0]; R = [  # pop, seconds, semitones, how far it slides up, over how long | knock, its semitones | what else is in it
        (A, .20, 0, 7, .07, 0, -2, 0), (E, .20, 5, 8, .06, 1, 1, "wet0"), (B, .22, 1, 7, .07, 2, -3, 0), (A, .20, -2, 9, .06, 3, 2, "spr1"), (B, .22, 4, 7, .07, 4, -1, "duck0"), (D, .20, 0, 9, .06, 5, 2, "wet2"),
        (C, .22, 6, 7, .06, 6, -4, 0), (D, .16, -1, 8, .07, 7, 2, "spr0"), (B, .22, 6, 9, .06, 0, -1, "wet1"), (C, .22, 2, 8, .07, 1, -2, "spr3"), (B, .20, -2, 9, .05, 2, 0, "duck2"), (A, .20, 2, 10, .05, 4, 2, "wet3")]
    for i, (p, n, st, up, ov, k, sk, xt) in enumerate(R):
        kn = damp(mix((knock(k, .08, sk), 0, 0), (box(k, .09, sk), 0, -2)), .02, .03, 4200); at = [.019, .016][i in (5, 7, 11)]; parts = [(kn, 0, -7), (pop(p, n, st, up, ov), at, 0)]
        if xt:
            j = int(xt[-1]); lay = {"wet": lambda: (bend(eq(hitp(*WET[j], .07, lows=300, floor=-9), highs=5000), -2, 5, .06), .006, -6), "spr": lambda: (decay(eq(bend(hitp(*SPR[j], .24, st=4, lows=350, floor=-14), -3, 3, .08), highs=5000), .06), .012, -7), "duck": lambda: (bend(eq(hitp(*DUCK[j], .13, lows=350, floor=-14), highs=4500), -2, 3, .06), .012, -10)}[xt[:-1]]()
            parts.append((lay[0], at + lay[1], lay[2]))
        L.put("kill", i, short(tidy(eq(mix(*parts), lows=110), floor=-64, tail=.04), .28, .12), ids=[p[0], BLOCK[k][0], BOX[k % 4]] + ([{"wet": WET, "spr": SPR, "duck": DUCK}[xt[:-1]][int(xt[-1])][0]] if xt else []), why="a small knock, and a pop that slides up out of it" + ({"wet": ", juicy", "spr": ", on a spring", "duck": ", with a duck in it"}[xt[:-1]] if xt else ""))
DRUM = ["j1yHC5OINdOWzv78HEf3", "ceoDX9yVgyKotVdcSPxu", "0y4ZN03BZTBKr1UFdMuS", "T2VNlfSYug6N5SnuoiJg"]
BITS = [("tJPRoOwSrFR1zdG5e7iZ", .12), ("qzZDfuomJlOmtCwTtJyE", .24), ("mhtq68dIPBwEcnGseoqd", .22), ("uCOYDDG1XnBG8leipjIy", .10)]
def bits(i, n=.6): g, t = BITS[i]; return fade(eq(cut(gen(g), t, t + n), lows=200, highs=6000), head=.02, tail=.15)
LOG = [("iriNELZIyThsZWQZ5RDy", 0), ("m2YDSxcIWy7I7MgJaMt3", 0), ("cf6h9nMi6K7pKXpTuBPF", .05), ("RcFD2FEGnTG3BfhEAuB1", 0)]
def bigkill():
    for i, (g, st, b, sb, half) in enumerate([(0, 0, 0, -6, .15), (0, -3, 2, -4, .16), (1, 12, 0, -8, .14), (0, 2, 1, -7, .15)]):
        log = decay(varispeed(hitp(*LOG[g], .8, lows=45, floor=-12), st), half); wood = decay(eq(bonkbody(b, .5, sb), highs=3500), .10)
        x = mix((log, 0, 0), (wood, 0, 0), (hitp(CR, 0, .16, st=-3, floor=-11), 0, -4), (decay(eq(hitp(DRUM[i], 0, .5, lows=45), highs=900), .09), 0, -5), (damp(hitp(*BLOCK[(3 * i + 1) % 8], .1, st=-1 + i, floor=-9), .03), .30, -11), (damp(hitp(*BLOCK[(3 * i + 4) % 8], .1, st=2 - i, floor=-9), .03), .41 + .03 * i, -14))
        L.put("bigkill", i, short(tidy(x, floor=-50, tail=.12), .75, .3), ids=[LOG[g][0], NG if b == 0 else COCO[b - 1][0], CR, DRUM[i]], why="a mallet on a hollow log, and two bits of wood coming down")
# ---- what hurts you is LOW, DULL and CLOSE ----
THUD = [("u5V3yg7o7qIegzUH7rsn", 0), ("9lIFEyXuBee0c2hogkfb", 0), ("e3zh3ixqxNbXG8Jx5xV1", .01), ("e1erDfU5wrsp43HYO1l4", .06), ("OrQlOqvWYGMsrAn8bV0D", 4.48), ("FOiQZNe8pKYRDQ1v0Q8c", 1.57), ("d4rAZJQhr8YhCENaL23z", 1.99), ("NN85ZURM33FPlKZDpDBz", 2.73)]
BEEP = "RwvAO32aqBltYLyPOYkH"
def blow(i):
    g, t = THUD[i]; sh = bend(hitp(NG, 0, .4, st=[-9, -11, -8, -10, -12, -9, -10, -8][i]), 3.5, -2.5, .2)
    return eq(drive(mix((hitp(g, t, .16, lows=45), 0, 0), (eq(hitp(DRUM[i % 4], 0, .25, st=3, lows=50), highs=400), 0, -4), (eq(sh, highs=900), .004, -1)), 6), highs=1300, bell=[(330, 3, .8)])
def beep(hz_st, n): return decay(fade(short(eq(varispeed(cut(gen(BEEP), .012), hz_st), lows=350, highs=1500), n, n * .75), head=.012), .09)
def hurt():
    for i in range(8):
        x = short(decay(blow(i), .09), .36, .16)
        if i < 4: x = mix((x, 0, 0), (beep([9, 8, 10, 9][i], .15), .2, -11), (beep([5, 4, 5, 4][i], .24), .335, -11)); x = short(x, .58, .12)
        L.put("hurt", i, tidy(x, tail=.05), ids=[THUD[i][0], DRUM[i % 4], NG] + ([BEEP] if i < 4 else []), why="a dull thud, the shell hums and falls" + (", two notes from the suit" if i < 4 else ""))
# ---- things that break and land ----
ICE = [("kQAw74lAPCTNkhVaqQKb", .13), ("7TiTXIFm6iusD2msLOjc", .15), ("mEWfL9X5KfX9ECuC8GDC", .10)]
SHARD = [("osbeAEwaD4fGOOpQfaIx", .17), ("cW3zB0JjTjGDbaQMG5Ap", .05), ("cHZ4yLFzfRH2HDqddfJi", 0), ("vf8xm7iGDx1JCNxk354k", .09)]
def pot():  # replaced in the second session: cut/sky.py delivers it now, in crockery
    for i, (g, st, k, sk, b) in enumerate([(0, -8, 1, -4, 0), (1, -9, 1, -7, 1), (1, -7, 2, -3, 2), (0, -10, 1, -6, 3), (1, -8, 1, -2, 1)]):
        crunch = lift(eq(hitp(*ICE[k], .5, lows=180, st=sk, floor=-12), highs=6500), .4); sh = varispeed(lift(eq(hitp(*SHARD[g], .6, lows=400, floor=-12), highs=9000), .3), st)
        x = mix((crunch, 0, 0), (sh, .004, -5), (box(b, .13, -4), 0, -2)); L.put("pot", i, short(tidy(eq(x, highs=7000, bell=[(3600, -4, .8)]), floor=-48, tail=.08), .5, .28), ids=[ICE[k][0], SHARD[g][0], BOX[b]], why="it caves in, and the shards settle")
DEEP = [("hp2yrSxM87PoIsNu46P2", .04), ("OInYAm7OlxRw0o8qAAQF", .02), ("KKlaU64CEb64n6jrCs0c", .23), ("74AlkUZMPN3VPT7fCgBa", .30)]
LAND = [("ApkWXzYI5TJaKs8G61Di", .13), ("yM2KBujMt6BkjJsHStr6", .29), ("GLjM28j3HabkHuOx59GU", .40), ("hQnWnX4q7EaRiXTiFVeF", .28)]
GRIT = [("3piBfnf3Kqdr3ryNOkv7", 1.82), ("zXIwD2EHssJsFQABYEug", 1.44), ("2ArfHpV71O43xuy9T1Gb", 2.17), ("BHNYCLXyIGbCxrTJ18l0", 3.80)]
def grit(i, n=.45): g, t = GRIT[i]; return fade(eq(cut(gen(g), t, t + n), lows=500, highs=7000), head=.03, tail=.2)
def slam():
    for i in range(4):
        x = mix((hitp(*LAND[i], .35, lows=40, floor=-9), 0, 0), (decay(hitp(*DEEP[i], .7, lows=38, st=4), .24), 0, 0), (grit(i, .65), .1, -10)); L.put("slam", i, short(tidy(x, floor=-56, tail=.2), .85, .35), ids=[LAND[i][0], DEEP[i][0], GRIT[i][0]], why="soft body, deep ground, dust and grit")
def comet():
    for i, (h, d, st) in enumerate([("1MupZ4A06xMUV1oyZHqh", 0, 0), ("VJMJUQit6pgsArY6IEKb", 1, -5)]):
        T = [.78, .86][i]; w = bend(cut(gen(h), .1, 1.4), 5, -3, T * 1.6)[:, :int((T + .02) * SR)]; w = fade(w * np.linspace(.2, 1, w.shape[1]) ** 1.3, tail=.03)
        air = eq(gen("BIWYM8NNJ0dEEK8lJxog"), lows=300, highs=2600); air = bend(cut(air, .5, 2.4), 7, -4, T * 1.6)[:, :w.shape[1]]; air = fade(air * np.linspace(.15, 1, w.shape[1]) ** 1.5, tail=.03)
        x = mix((eq(w, highs=4000, lows=150), 0, -6), (air, 0, -7), (hitp(*DEEP[d], 1.0, lows=35), T, 1), (hitp(*LAND[d], .3, lows=40), T, -4), (eq(hitp(["9QM0FlPbw8BNX6Z5uze4", "GjqcsBDElRjlzDguLOlQ"][i], 0, .9), highs=2500), T, -5))
        y = tidy(x, floor=-60, tail=.3); L.put("comet", i, y, ids=[h, "BIWYM8NNJ0dEEK8lJxog", DEEP[d][0], LAND[d][0]], why="a falling howl, then the ground", hit_at=round(T, 3), slow=True)
def boom():
    G = ["9QM0FlPbw8BNX6Z5uze4", "wBwIRRAEtNvLmePWrrQQ", "oW9GvB3LJ5fIzQxkjNqp", "GjqcsBDElRjlzDguLOlQ", "9QM0FlPbw8BNX6Z5uze4"]
    for i, g in enumerate(G):
        puff = varispeed(hitp(*PUFF[[0, 1, 2, 3, 1][i]], .45, lows=140, floor=-14), [-9, -8, -10, -7, -11][i]); body = hitp(g, 0, .85, st=[0, 0, 0, 0, -3][i], lows=40)
        x = mix((drive(body, 10), 0, 0), (decay(hitp(*DEEP[i % 4], .5, lows=40, st=5), .09), 0, -7), (eq(puff, highs=3500), .012, -1), (grit(i % 4, .5), .2, -9)); L.put("boom", i, short(tidy(eq(x, highs=7000), tail=.2), [.85, .75, .8, .9, .85][i], .45), ids=[g, DEEP[i % 4][0], PUFF[[0, 1, 2, 3, 1][i]][0], GRIT[i % 4][0]], why="a round puff that blooms, then debris")
# ---- the weapons ----
def thorns():
    for i, (g, t, st, k, ss) in enumerate([("d6Oufo0OPl6oMjbVsE2B", .37, 12, 0, 4), ("CQWLrR9cSaC4wPI7OMHA", .18, 14, 1, 2), ("4hhx1KzLEi76O97mbTkY", .21, 11, 3, 6), ("GjtvPEjLI12DZOWRe4TS", .26, 15, 1, 7)]):
        band = bend(hitp(g, t, .5, st=st, lows=150, floor=-11), -3, 1.5, .1); sp = hitp(*SPR[k], .22, st=ss, lows=300, floor=-14)
        x = mix((band, 0, 0), (sp, .003, 2), (knock(i + 2, .04, 9), 0, -6)); L.put("thorns", i, short(damp(x, .1, .06, 7500), .25, .1), ids=[g, SPR[k][0], BLOCK[(i + 2) % 8][0]], why="a small rubber twang on a tick")
PUFF = [("pwjM0OeWlHpZgoZjCUxk", .15), ("nJ5nNeYEHw4e55WV7ThT", .09), ("PSXBXC2MMlwjG3QW378c", .18), ("gKbONSr4QdzEkVpudUOd", .22)]
WET = [("oaXXy3wBR30i8JKWc2fC", 1.03), ("g8UDvRkQsgwOpCGZqpFr", 1.11), ("B8ePs0iVFCaJrMeK8Fc8", 1.12), ("vna8tEoOR4fRbsPbonqE", .97)]
def spore():
    for i in range(3):
        x = mix((varispeed(hitp(*PUFF[i], .4, lows=140, floor=-20), [-5, -4, -6][i]), 0, 0), (eq(hitp(*WET[i], .2, lows=200, st=-5, floor=-9), highs=2400), .01, -3)); L.put("spore", i, short(tidy(eq(x, highs=2700, bell=[(500, 3, .7)]), tail=.12), .52, .25), ids=[PUFF[i][0], WET[i][0]], why="an airy puff with a wet lip")
def sporepop():
    P = [("QPnLj1eUQhYdKhjsOEFg", 4.15), ("aYlPnNwkEkplnvQ4OE0v", 3.20), ("QPnLj1eUQhYdKhjsOEFg", .34), ("aYlPnNwkEkplnvQ4OE0v", 1.54)]
    for i in range(4):
        x = mix((varispeed(hitp(*P[i], .2, lows=70, floor=-8), [-5, -7, -4, -6][i]), 0, 0), (hitp(*WET[i], .22, lows=150, floor=-9), .006, -5)); L.put("sporepop", i, short(damp(x, .13, .08, 7000), .28, .14), ids=[P[i][0], WET[i][0]], why="a round pop with juice in it")
RUB = [("HfMyjdvyoJIK2SB13Dze", .37), ("down03PQBC5VhiTWWBWh", 0), ("7WmJnHjDoVZXF4eJ1Ylb", 0), ("9XnlQ8Lm2V5Cxwn8HqHw", .18)]
SHIM = [("mrpLGZt3Bykw3fW2fGCs", .16), ("X1jvRKjqdDHy8Vt7JvSe", .31), ("59q6cZExOAgNRvd3sMWg", .15), ("Qvh0FqFbie1NDsyMjVl9", .33)]
def shield():
    for i in range(4):
        x = mix((hitp(*RUB[i], .3, lows=90, st=[3, 4, 2, 5][i]), 0, 0), (decay(hitp(*SHIM[i], .36, lows=700, st=3), .12), .004, 1)); L.put("shield", i, short(tidy(eq(x, highs=8000), tail=.1), .34, .16), ids=[RUB[i][0], SHIM[i][0]], why="rubber tonk, small electric shimmer")
def pew():
    for i, (g, a, st, n) in enumerate([("39KKXihUw3sMXkowJMXM", 0, 5, .22), ("GO9Jz73I5LTvYjdBjknm", 0, 4, .21), ("fOkYVFJSElPXKqLtBrTE", 0, 3, .22), ("TyuDQUQNUjLLTjPlCccF", 0, 2, .19), ("39KKXihUw3sMXkowJMXM", .03, 8, .18), ("GO9Jz73I5LTvYjdBjknm", .02, 2, .22)]):
        x = varispeed(cut(eq(gen(g), lows=150), a), st); L.put("pew", i, tidy(fade(short(eq(x, highs=5000, bell=[(3000, -4, .8)]), n, n * .6), head=.003), floor=-54, tail=.03), ids=[g], why="a chirp that falls")
def rivet():
    S = [("wAWrGUUhiocrAs1HrNgp", .41), ("ZD64kGTA6uzgtYvDyrTf", .33), ("Y3ySZHbS9ass2eVuBuTY", .46)]
    for i, (g, t, st, k, ps) in enumerate([("R29QZiz5C5T4br57fHCr", .29, -3, 0, 2), ("YmaVaUg4g6Khlm1j8a76", .61, -2, 1, 3), ("5r2uHukHAXcmpt1ith6p", .10, -4, 2, 0), ("uaAmUxogcktpUkdk5XUg", .72, -3, 3, 1), ("R29QZiz5C5T4br57fHCr", .29, -1, 1, -1), ("uaAmUxogcktpUkdk5XUg", .72, -5, 0, 4)]):
        gap = [.05, .055, .046, .06, .043, .057][i]; q = S[i % 3]; w = S[(i + 1) % 3]
        chk = mix((damp(hitp(*q, .05, st=-5 - i % 3, lows=350, floor=-9), .014, .02, 6500), 0, 0), (damp(eq(hitp(g, t, .05, st=st, lows=300, floor=-12), highs=3500), .012), .002, -7))
        tunk = mix((damp(hitp(*PAN[k], .16, st=ps, lows=140, floor=-11), .028), 0, 0), (damp(hitp(*w, .05, st=-9, lows=250, floor=-9), .014, .02, 5000), 0, -2), (box(i, .1, -2), 0, -5)); x = mix((chk, 0, -2), (tunk, gap, 0))
        L.put("rivet", i, short(tidy(eq(x, highs=7000), tail=.05), .19, .08), ids=[g, q[0], w[0], PAN[k][0], BOX[i % 4]], why="chk of the latch, tunk of the stud")
def sweep(x, lo, hi, T, at=.45, q=2.2):
    """steady recorded air pressed into one whip: a band that rises to its peak and falls again, and nothing around it"""
    n = int(T * SR); t = np.arange(n) / n; f = lo * (hi / lo) ** np.where(t < at, np.sin(np.pi / 2 * t / at), np.cos(np.pi / 2 * (t - at) / (1 - at)).clip(0) ** .7); y = np.zeros((2, n)); K = 12; fs_ = np.geomspace(lo * .7, hi * 1.5, K)
    for fc in fs_: y += signal.sosfilt(signal.butter(2, [fc / 1.18, fc * 1.18], "band", fs=SR, output="sos"), x[:, :n]) * np.exp(-(np.log2(f / fc) * q) ** 2)
    return y * np.where(t < at, (t / at) ** 2.2, np.cos(np.pi / 2 * (t - at) / (1 - at)) ** 2)
def thwip():
    A, B = "m7WF2qWmQCENUMIMW92o", "mGmOCAWlBzOTsTRlfxdc"
    for i, (g, a, st, lo) in enumerate([(A, .125, 2.5, 330), (B, .075, 1, 330), (A, .13, 5, 300), (B, .08, 3.5, 300), (A, .12, 0, 380), (B, .07, -1, 380)]):
        c = eq(varispeed(cut(gen(g), a, a + .24), st), lows=lo, bell=[(1500, 5, .6)]); air = sweep(cut(gen("BIWYM8NNJ0dEEK8lJxog"), .5 + .3 * i, 1.2 + .3 * i), 800 + 90 * i, 2300 + 150 * i, .16, .4, 2.0)
        L.put("thwip", i, short(tidy(mix((fade(c, head=.004), 0, 0), (air, .0, -13)), floor=-30, tail=.05), .2, .08), ids=[g, "BIWYM8NNJ0dEEK8lJxog"], why="a thin stick whipped through the air", slow=True)
TW = [("Y19Sd1f35ddE29xRbh0b", .27), ("Oi1TqaOhXLVc9p9ck22p", .30), ("pM8SGAAhyx61eXvRKLQX", .35), ("iZWTB4DjRcPxmsTuI5xN", .24)]
BAND = [("d6Oufo0OPl6oMjbVsE2B", .37), ("CQWLrR9cSaC4wPI7OMHA", .18), ("4hhx1KzLEi76O97mbTkY", .22), ("GjtvPEjLI12DZOWRe4TS", .26)]
THROW = [("m7WF2qWmQCENUMIMW92o", .06), ("mGmOCAWlBzOTsTRlfxdc", .03)]
def twang():
    for i, (st, gap, k) in enumerate([(3, .105, 0), (5, .095, 1), (2, .115, 1), (6, .09, 0)]):
        parts = []
        for j in range(4):
            g, a = THROW[(k + j) % 2]; w = eq(varispeed(cut(gen(g), a, a + .4), st + 1.2 * j), lows=260, highs=7000, bell=[(1100, 5, .7)]); parts.append((fade(short(w, .16, .07), head=.02), gap * j, -3.5 * j))
        L.put("twang", i, short(tidy(mix(*parts), floor=-40, tail=.08), .5, .2), ids=[THROW[0][0], THROW[1][0]], why="something flat goes off spinning: fwip fwip fwip", slow=True)
def drone():
    for i, (g, st, k) in enumerate([("jJtbE2sKcfORhEV701N3", 9, 0), ("hwuvYPSA8GFDB4WWSs2j", 9, 3), ("jJtbE2sKcfORhEV701N3", 13, 5), ("jJtbE2sKcfORhEV701N3", 6, 6)]):
        z = cut(eq(gen(g), lows=500, highs=9000), 0, .36); z = varispeed(z, st - 5)[:, :int([.11, .1, .08, .13][i] * SR)]; z = fade(z, head=.006, tail=.02)
        x = mix((eq(z, highs=7000), 0, 0), (knock(k, .05, 8), secs(z) - .008, -3), (hitp("ZD64kGTA6uzgtYvDyrTf", .33, .04, lows=900), secs(z) - .008, -6)); L.put("drone", i, tidy(eq(x, highs=8000), tail=.03), ids=[g, BLOCK[k][0], "ZD64kGTA6uzgtYvDyrTf"], why="zip, tk")
SNAP = [("Y3ySZHbS9ass2eVuBuTY", .46), ("6eLqUPr9wBWOHpsegCFv", 0), ("wAWrGUUhiocrAs1HrNgp", .41), ("8zB5PbkL6lDAUyaK6nCf", .105)]
BZZ = [("8FJByr7LwxGJlZwhKOjp", .16), ("FVAtbVaBoExi6WDFREOK", .10), ("VLsNboMy1KhbmJPBTee4", .02), ("eOjwlSplLEv6DFEKl1IJ", .07)]
def zap():
    for i, (g, st, n, h) in enumerate([(0, 0, .20, 0), (1, 3, .17, 1), (3, -2, .22, 2), (2, 1, .19, 3), (1, -3, .21, 0), (0, 5, .16, 2)]):
        b = eq(varispeed(cut(gen(BZZ[g][0]), BZZ[g][1], BZZ[g][1] + n * 1.5), st), lows=170, highs=8000, bell=[(3700, -5, .7), (700, 4, .8)])[:, :int(n * SR)]; t = np.arange(b.shape[1]) / SR
        b = b * (1 - .75 * (t / n) ** 2) * (1 - .55 * ((t > n * .55) & (np.sin(2 * np.pi * 38 * t) < 0)))  # it stutters as it dies
        x = mix((fade(b, head=.002, tail=.03), .004, 0), (damp(hitp(*SNAP[h], .05, lows=300, floor=-9), .015), 0, -4)); L.put("zap", i, short(tidy(x, floor=-50, tail=.03), n + .01, .05), ids=[BZZ[g][0], SNAP[h][0]], why="bzzt: a snap, and a buzz that stutters out")
def rocket():
    for i, (g, t) in enumerate([("ZbgwU2UbL2MQhAZLFRnJ", .37), ("lWPnyUKrDVZkuRH5QyiE", .21), ("Fv17EGmpBODK72rNqKCY", .31), ("eNRwKKAYWLlL0LRpu1rH", 0)]):
        s = eq(cut(gen("BIWYM8NNJ0dEEK8lJxog"), .55 + .3 * i, 1.1 + .3 * i), lows=700, highs=6500); s = decay(fade(s, head=.05, tail=.3), .15); x = mix((fade(eq(hitp(g, t, .5, lows=60, floor=-10), highs=3500), head=.005), 0, 0), (s, .04, -4)); L.put("rocket", i, short(tidy(eq(x, highs=8000), tail=.12), .55, .3), ids=[g, "BIWYM8NNJ0dEEK8lJxog"], why="foomp out of a tube, then breath")
GUST = [("0TSTyaG7GtFw4CEcIaMb", 0), ("suA2xsY2trhgdNelCU4z", 0), ("72WDWMsDrsES58tTs6zj", 0), ("4a7wNgO9uqAbyn0PLXjT", .20)]
def frost():
    for i, (g, st, a) in enumerate([(2, 0, .02), (1, -2, .18), (2, 3, .10), (3, 1, .24)]):
        air = fade(varispeed(eq(cut(gen(GUST[g][0]), a, a + .95), lows=700, highs=11000, bell=[(3700, -4, .7)]), st), head=.03)
        low = fade(varispeed(eq(cut(gen(GUST[2][0]), .05 + .04 * i, .8), lows=500, highs=5000), -5), head=.03)
        x = mix((air, 0, 0), (low, 0, -5)); L.put("frost", i, short(tidy(eq(x, highs=10000), floor=-50, tail=.12), .62, .40), ids=[GUST[g][0], GUST[2][0]], why="a gust that freezes over, crackling", slow=True)
def ping():
    for i, (g, t, st, ts) in enumerate([("8384LjEemfu7f9C9lo1W", .91, -3, 2), ("ZZA5s9tcpqX0P2zqfkGq", .82, -4, 0), ("yC08GZv850I2u6BIKtWr", 1.50, -1.5, 4), ("P3dsP7nLIuC10hOcbgpF", .97, -6, 1), ("8384LjEemfu7f9C9lo1W", .91, -5.5, -1)]):
        ting = damp(eq(hitp(g, t, .3, st=st, lows=300, floor=-12), bell=[(3900, -8, .7)]), .11, .08, 8000); tonk = decay(eq(hitp(NG, 0, .2, st=ts, lows=150, floor=-11), highs=1500), .04)
        L.put("ping", i, short(tidy(mix((ting, 0, 0), (tonk, 0, -9)), floor=-56, tail=.08), .3, .14), ids=[g, NG], why="a steel disc, ting, off a hollow helmet")
MUD = [("1r13kTksrBStw50QBZAU", 0), ("cgFgtL83iv4A9PRRLtMB", 0), ("9FbYrbIRawxLBJjdG2tL", 0), ("fdiIOVWsLapSp7ciKG8u", 0)]
JUICE = [("JVBknnR5sTzuYxiWeLpl", .27), ("gROfMPs2y0fTXXSxEJCm", .23), ("AHvACIi1smspRWT3S1Kw", .20), ("5P3WHQbsfS3J4jnU2X88", .09)]
def splat():
    for i, (g, st, j, sj, w) in enumerate([(3, 1, 0, -6, 2), (1, -2, 0, -4, 1), (3, -1, 0, -7, 2), (3, 3, 1, -7, 2), (3, -4, 0, -8, 1)]):
        mud = lift(hitp(*MUD[g], .55, st=st, lows=70, floor=-14), .33); jus = lift(eq(hitp(*JUICE[j], .4, st=sj, lows=300, floor=-12), highs=6000), .2)
        x = mix((mud, 0, 0), (jus, .008, -3), (bend(eq(hitp(*WET[w], .16, lows=250, st=-3, floor=-9), highs=3500), -3, 4, .09), .10 + .015 * i, -5)); L.put("splat", i, short(tidy(eq(x, highs=7000, bell=[(3600, -3, .8)]), floor=-50, tail=.1), .5, .28), ids=[MUD[g][0], JUICE[j][0], WET[w][0]], why="the slap, and then the mud lets go")
def whoopee():
    E = [("lvB5y7sHrBkpKsVm7lZ0", .72, .42, 1, 0), ("azAuzmy8z0fCSMi8SkDn", .20, .55, 3, -2), ("sQFH44SXfHA93an0D5r6", .61, .8, 2, -3), ("B967VJmQAiAHvC2IK2Mo", 4.41, .40, -3, 2), ("lvB5y7sHrBkpKsVm7lZ0", 2.50, .62, -2, 2), ("azAuzmy8z0fCSMi8SkDn", 4.60, .75, 0, 0), ("sQFH44SXfHA93an0D5r6", 5.97, .52, 4, 1), ("lvB5y7sHrBkpKsVm7lZ0", 7.84, .54, 0, -4)]
    for i, (g, t, n, a, b) in enumerate(E):
        x = cut(eq(gen(g), lows=90), t - .01, t + n); x = bend(x, a, b, n) if a or b else x; L.put("whoopee", i, tidy(fade(eq(x, highs=6000), head=.004, tail=.05), floor=-30, tail=.04), ids=[g], why="a cushion with a tune of its own")
def crackle(x, seed, T, d0=.004, d1=.03):
    """a steady electric noise let through in sparks: thick at first, then further and further apart"""
    r = np.random.default_rng(seed); n = int(T * SR); g = np.zeros(n); t = 0
    while t < T - .02:
        a = int(t * SR); m = min(n - a, int(.03 * SR)); k = np.arange(m) / SR; g[a:a + m] = np.maximum(g[a:a + m], (.35 + .65 * r.random()) * np.exp(-t / (T * .42)) * np.minimum(1, k / .0004) * np.exp(-k / r.uniform(.002, .008))); u = t / T; t += (d0 + (d1 - d0) * u ** 1.5) * r.uniform(.4, 1.8)
    return x[:, :n] * g[:x.shape[1]]
def discharge():
    for i, (g, st, h) in enumerate([(3, -7, 2), (3, -9, 0), (0, -6, 2), (1, -8, 0)]):
        T = [.60, .66, .70, .56][i]; src = gen(BZZ[g][0]); a = BZZ[g][1]; f = lambda s, n0: eq(varispeed(cut(src, a, a + .42), s), lows=90, highs=6500, bell=[(3700, -6, .7), (600, 5, .8)])[:, :int(n0 * SR)]
        one = f(st, .62); n = min(int(T * SR), one.shape[1]); t = np.arange(n) / SR; one = drive(one[:, :n], 6)
        gate = np.where(t < .16, 1, (np.sin(2 * np.pi * (30 - 22 * t / T) * t) > -.2)) * np.exp(-t / .24); gate = signal.lfilter([.02], [1, -.98], gate); buzz = one * gate
        boom = decay(eq(hitp(["oyM7SqsMo4UNmlW3j58u", "P26QRTRohj6CKZ0oLdyD", "AQHfQCq02XYxQEl1r56V", "H9PuqaLs6XmZq0fl5rmR"][i], 0, .3, lows=55, floor=-12), highs=700), .05)
        x = mix((fade(buzz, head=.002, tail=.1), .004, 0), (damp(hitp(*SNAP[h], .06, lows=250, st=-4, floor=-9), .02), 0, -4), (boom, 0, -8)); L.put("discharge", i, short(tidy(eq(x, highs=8000), floor=-46, tail=.12), T, .25), ids=[BZZ[g][0], SNAP[h][0]], why="the big one: a fat bzzzt that stutters out")
# ---- the loops ----
def even(x, win=.25):
    """level the slow swells of a hold, keep its grain"""
    e = np.sqrt(signal.fftconvolve((x ** 2).mean(0), np.ones(int(win * SR)) / (win * SR), "same").clip(1e-12)); n = int(win * SR); e[:n // 2], e[-n // 2:] = e[n // 2], e[-n // 2 - 1]; return x / e
def mend(x, t, w=.012):
    """lay clean dust from a moment later over one click at t"""
    n = int(w * SR); a = int(t * SR) - n // 2; b = a + int(.07 * SR); k = np.sin(np.linspace(0, np.pi, n)) ** .5; y = x.copy(); y[:, a:a + n] = x[:, a:a + n] * np.sqrt(1 - k ** 2) + x[:, b:b + n] * k; return y
def ring(x):
    """level a loop as the ring it is, so that nothing dips or swells where it joins"""
    n = x.shape[1]; return even(np.concatenate([x, x, x], 1))[:, n:2 * n]
def holds():
    def out(name, x, g, why): x = ring(x); L.put(name, 0, x * (.6 / peak(x)), ids=[g], why=why, loop=True)
    out("beam", loop(even(eq(cut(gen("j3OCW3L9AaqArZxyX8pg", True), .1, 4.6), lows=60, highs=5000, bell=[(110, -5, .7), (800, 9, .6)])), .5), "j3OCW3L9AaqArZxyX8pg", "a warm buzz with grit")
    out("hold_slide", loop(even(drive(eq(mend(cut(gen("SvTOblFBjBW0OWYeGmPH", True), .15, 3.62), 2.865), lows=120, highs=6500), 9)), .42), "SvTOblFBjBW0OWYeGmPH", "plastic on dust")
    out("hold_grind", loop(even(eq(varispeed(cut(gen("Fq3YEfOsYw0PY1C8hCRp", True), .2, 4.7), -5)[:, :int(5.3 * SR)], lows=220, highs=4200, bell=[(3300, -9, .6), (800, 6, .7)])), 1.5), "Fq3YEfOsYw0PY1C8hCRp", "steel on a rail, darkened")

# ---- his boots ----
def steps():
    D = [("8MMyevMqSPlJSNBthe1l", .11), ("SRSsZ3hX2qWBOQ77HUmw", 1.82), ("9rgvATL59NqdSltXvg7M", .34), ("8MMyevMqSPlJSNBthe1l", 3.66), ("SRSsZ3hX2qWBOQ77HUmw", 3.56), ("9rgvATL59NqdSltXvg7M", 4.88), ("8MMyevMqSPlJSNBthe1l", 1.11), ("NPITlRZn8kejHqfyt5CP", 5.21)]
    M = [("3piBfnf3Kqdr3ryNOkv7", 1.82), ("3piBfnf3Kqdr3ryNOkv7", 3.24), ("3piBfnf3Kqdr3ryNOkv7", 5.47), ("2ArfHpV71O43xuy9T1Gb", .99), ("2ArfHpV71O43xuy9T1Gb", 3.13), ("BHNYCLXyIGbCxrTJ18l0", 1.35), ("3piBfnf3Kqdr3ryNOkv7", 4.74), ("3piBfnf3Kqdr3ryNOkv7", 3.97)]
    K = [("sk0EkrnMCMjG3GhFOvYX", 1.68), ("ZWJEqU0rMDRNjkiQRJqo", 4.63), ("sk0EkrnMCMjG3GhFOvYX", 3.47)]
    for i, (g, t) in enumerate(D):   # powder: a soft push of the ground with a breath of dust over it, no click at all
        x = eq(hitp(g, t, .14, lows=90, floor=-8), highs=900, bell=[(300, 4, .7)]); dust = eq(varispeed(hitp(*PUFF[i % 4], .14, lows=250, floor=-12), [1, -1, 2, 0, 3, -2, 1.5, -.5][i]), lows=300, highs=2200)
        L.put("step_moon", i, short(tidy(fade(mix((damp(x, .03, .05), 0, 0), (decay(fade(dust, head=.012), .03), .004, -1)), head=.007), tail=.05), .14, .07), ids=[g, PUFF[i % 4][0]], why="one small boot in powder")
    for i, (g, t) in enumerate(M):
        L.put("step_mars", i, short(tidy(damp(fade(eq(hitp(g, t, .13, lows=280, floor=-8), highs=6000), head=.003), .026, .04, 6000), tail=.04), .12, .06), ids=[g], why="one small boot on grit")
    for i in range(8):               # moss: it gives, and it sucks at the sole as it lets go
        g, t = K[i % 3]; press = damp(eq(hitp(g, t, .1, lows=110, st=[0, 1, -1, .5, -2, 1.5, -.5, -1.5][i], floor=-8), highs=1300, bell=[(320, 5, .7)]), .022, .03)
        suck = bend(eq(hitp(*WET[(i + i // 4) % 4], .06, lows=300, st=[-3, -1, -4, 0, -2, 1, -5, -.5][i], floor=-9), highs=2600), -4, 5, .05); suck = decay(fade(suck, head=.006, tail=.04), .025)
        L.put("step_dark", i, short(tidy(fade(mix((press, 0, 0), (suck, .011 + .003 * (i % 3), -3)), head=.004), tail=.05), .15, .07), ids=[g, WET[(i + i // 4) % 4][0]], why="one small boot in wet moss")
def jump():
    for i, (a, st, lo, hi, T, at, c, ca, cb) in enumerate([(.6, -6, 420, 2100, .28, .60, "zMTBkxCP9SEC3Yy4d3yL", .15, .4), (1.3, -5, 460, 2400, .25, .56, "1sZ0XmfRGBpIdVbZ4d1k", 0, .22), (.9, -7, 390, 1900, .30, .62, "sEwT3Ilz8zoFTbNlOydl", .2, .46), (1.7, -6, 440, 2250, .26, .58, "XMeW3rCFoVMas56D23cA", .08, .34)]):
        air = sweep(varispeed(eq(cut(gen("BIWYM8NNJ0dEEK8lJxog"), a, a + .7), highs=9000), st), lo, hi, T, at, 1.5); cloth = eq(fade(cut(eq(gen(c), lows=300), ca, cb), head=.03, tail=.1), highs=5000)
        L.put("jump", i, tidy(mix((air, 0, 0), (cloth, .01, -13)), floor=-34, tail=.05), ids=["BIWYM8NNJ0dEEK8lJxog", c], why="a breath of air that goes up, and his suit", slow=True)
def land():
    for i, (g, t) in enumerate([("Zwx0XJXwom8nAm74groJ", 4.44), ("DnztHntQzaloVAeFMrjK", 2.41), ("oEaP4HdKn512Amyih4lN", 2.68), ("Jh2oB7ikP0JqZ2wsdBwN", 4.25), ("Zwx0XJXwom8nAm74groJ", .50)]):
        d = fade(eq(varispeed(hitp(*PUFF[i % 4], .25, lows=300, floor=-12), [-3, -5, -2, -4, -1][i]), highs=3500), head=.006); thud = damp(eq(hitp(g, t, [.26, .26, .15, .09, .26][i], lows=65, floor=-8), bell=[(300, 6, .6)]), .06)
        x = mix((thud, 0, 0), (decay(d, .045), .006, -4), (eq(damp(hitp(*GRIT[i % 4], .1, lows=500, floor=-9), .03), highs=6000), .012, -9)); L.put("land", i, short(tidy(eq(x, highs=5500), tail=.06), [.24, .22, .23, .21, .24][i], .12), ids=[g, PUFF[i % 4][0], GRIT[i % 4][0]], why="both boots, and the dust they raise")
def whoosh():
    for i, (a, st, lo, hi, T, at) in enumerate([(1.6, -11, 260, 1150, .4, .42), (.8, -11, 230, 1150, .44, .5), (1.2, -11, 290, 1350, .34, .38), (.6, -12, 210, 1050, .45, .4), (1.0, -10, 280, 1450, .32, .5), (1.4, -11, 240, 1200, .38, .33)]):
        x = sweep(varispeed(eq(cut(gen("BIWYM8NNJ0dEEK8lJxog"), a, a + .8), highs=7000), st), lo, hi, T, at, 1.6); L.put("whoosh", i, tidy(eq(x, lows=110, highs=3600), tail=.04), ids=["BIWYM8NNJ0dEEK8lJxog"], why="one soft dark gust going past", slow=True)
def slide():
    for i, (g, t) in enumerate([("OZ6zPvsBZ0WxaNYKYpZx", 3.20), ("eEJ5rIZQUuRfcLlIjB89", .87), ("MePmg6WjkwBnh55ncwuj", 3.66), ("PoL3ihGpwpGBFso3ToEe", 2.79)]):
        s = fade(eq(cut(gen("SvTOblFBjBW0OWYeGmPH"), .4 + i * .5, .8 + i * .5), lows=200, highs=6000), head=.05, tail=.2); x = mix((hitp(g, t, .4, lows=80), 0, 0), (s, .03, -3)); L.put("slide", i, short(tidy(eq(x, highs=7000), tail=.12), .4, .2), ids=[g, "SvTOblFBjBW0OWYeGmPH"], why="the shell comes down and goes")
def bhop():
    for i, (k, st, s) in enumerate([(0, 6, 0), (3, 7, 1), (5, 5, 3), (6, 6, 2)]):
        x = mix((knock(k, .08, st), 0, 0), (eq(hitp(*SPR[s], .1, st=7, lows=300), highs=4500), .004, -9)); L.put("bhop", i, short(damp(x, .03, .03, 6500), .12, .05), ids=[BLOCK[k][0], SPR[s][0]], why="a wooden tk with a spring in it")
def grind():
    C = ("CVtH3PK3SYFRTYEezIfM", 3.87)
    for i, (r, st, k, ps, d) in enumerate([(C, -2, 3, 0, 2), (C, 1.5, 3, 2.5, 2), (C, -3.2, 1, -2, 2), (C, -.5, 1, 0, 1)]):
        clank = decay(hitp(*PAN[k], .33, st=ps, lows=350, floor=-11), .07); scr = eq(cut(varispeed(cut(gen("Fq3YEfOsYw0PY1C8hCRp"), .5 + .6 * i, 1.0 + .6 * i), -4), 0, .3), lows=500, highs=5000); scr = decay(fade(scr, head=.02, tail=.15), .12)
        x = mix((decay(hitp(*r, .33, st=st, lows=180, floor=-8), .07), 0, -3), (clank, 0, d), (scr, .02, -5)); L.put("grind", i, short(tidy(eq(x, highs=8000, bell=[(3700, -4, .9)]), tail=.08), .33, .16), ids=[r[0], PAN[k][0], "Fq3YEfOsYw0PY1C8hCRp"], why="steel soles clank on a rail and bite")
def blink():
    for i, (g, t, st) in enumerate([("aYlPnNwkEkplnvQ4OE0v", 1.54, 3), ("QPnLj1eUQhYdKhjsOEFg", .34, 5), ("aYlPnNwkEkplnvQ4OE0v", 3.20, 0)]):
        pop = hitp(g, t, .16, lows=120, st=st, floor=-9)[:, ::-1]; pop = decay(pop, 9); n = pop.shape[1]; pop = fade(pop * (np.arange(n) / n) ** .6, head=.02, tail=.004); T = secs(pop)
        air = eq(varispeed(hitp(*PUFF[i], .3, lows=160, floor=-14), -4), highs=3000); x = mix((pop, 0, 0), (decay(air, .05), T - .012, -6))
        L.put("blink", i, short(fade(tidy(x, floor=-34, tail=.08), head=.01), .35, .1), ids=[g, PUFF[i][0]], why="a pop run backwards, then a drop of air", slow=True)

for f in (hit, crit, bonk, kill, bigkill, hurt, slam, comet, thorns, spore, sporepop, shield, pew, rivet, thwip, twang, drone, zap, rocket, boom, frost, ping, splat, whoopee, discharge, holds, steps, jump, land, whoosh, slide, bhop, grind, blink):
    if not ONLY or f.__name__ in ONLY or f.__name__ in ("holds", "steps") and any(o.startswith(("beam", "hold", "step")) for o in ONLY): f()
L.done()
