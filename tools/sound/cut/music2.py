"""music2.py: the second MUSIC lane: Pebble, Brrrr-9, home and the camp by night, and what is better than before.   (venv/bin/python cut/music2.py [name ...])
What it plays with is music.py's and world.py's own hands (the ring, the drummer, the levelling); neither of them delivers anything from here."""
import sys, os; HERE = os.path.dirname(os.path.abspath(__file__)); sys.path[:0] = [os.path.dirname(HERE), HERE]
ARGS = sys.argv[1:]; sys.argv = [sys.argv[0], "-"]; import music as M, world as W; sys.argv[1:] = ARGS
from kit import *
ONLY = set(ARGS); L = Lane("music2"); M.L = L; M.ONLY = ONLY; song, want = M.song, M.want

# ---- the riots --------------------------------------------------------------------------------
song("fight_pebble", 0, "VmLXmA9lhg71EG9mCMLT", 138, 4, 25, 65, 0.0022, 7, minor=False, head=50, why="a wind-up orchestra: toy piano, ukulele, kazoos, a jug; it came back from the booth twice as the best of four")
song("fight_pebble", 1, "w0307iQnvcPtGxMfm30S", 138, 4, 17, 65, -0.0040, 7, minor=False, head=36, why="the same band as a cartoon march, brasher")
song("fight_brrrr", 0, "yQ8wawFFzVQaFhkVyxig", 132, 3, 29, 77, 0.000, 0, minor=False, head=48, src=lambda x: varispeed(x, -.0031), why="a skating waltz: rink organ, sleigh bells, brass and strings; the take ran 12 ms a minute fast and is laid on the grid")
song("fight_moon", 0, "tlb2CzRepJMm55qVls2m", 124, 4, 21, 57, -0.0024, 2, head=40, why="a music box and a theremin over a stomping junkyard band; stands in for the rock band that could have been from any game")

# ---- half awake ------------------------------------------------------------------------------------
BOX, PEAS, SPOON, WIND = ["pwGLFVJwn3dkmor4Evy4", "pJ6xFzY6e0zf9wUlKxPu", "ZB0oxcLLKDWxisFlSVrq", "ujktZFgqZefCwSMD1sl6"], ["6Wf7ZK3eTs3bJ62xBYUN", "ByVmnVta4dpsg7uBHIdt", "gkaH8qwOSGMRITm13PCI", "P47Cl7wQqLT9lLMio7Fw"], ["nZboyiNNGOFGRn10E5OY", "oblyYOkD1QbDhawaFazw", "0rZ73m1Me72gUghDHtgZ"], "yQnIsxS5cBeabJlLLTw2"
BELLS, SKATE = ["qYNLSGsFAGxGKLxBQ209", "xBlBY9CfddnaklI2OEg1", "xgcOw23z3ht3GitChffh"], ["z89wdBakwBHSSzSsTI8L", "ewZpwrs9fD0r9kwqCxn7"]
if want("drums_pebble"):         # a room full of toys that has been wound up: the off-beat falls late (.61 of the beat), as everything on that world does
    d = M.Drummer(138, 4, 16, 6); bx, pe, sp, tk, bk = M.kit_of(BOX, n=.4), M.kit_of(PEAS, n=.25), M.kit_of(SPOON, n=.2), M.kit_of(M.TICK, n=.05), M.kit_of(M.BLOCK)
    d.play(bx, ["8... 6...", "8... 6..4", "8... 6...", "8..5 6...", "8... 6...", "8... 6..4", "8... 6...", "8... .5.5"], 0, dull=(260, 2200), lows=40, swing=.22, late=.002)
    d.play(pe, ["..7. ..7.", "..7. ..7.", "..7. ..7.", "..7. .47.", "..7. ..7.", "..7. ..74", "..7. ..7.", "..7. 4567"], -3, dull=(1200, 8000), lows=170, swing=.22, late=.006, where=.15)
    d.play(sp, ["6.45 .45.", "6.45 .4..", "6.45 .45.", "6.45 ..56", "6.45 .45.", "6.45 .4..", "6.45 .45.", "6... ...."], -5, dull=(1200, 8000), semis=2, swing=.22, where=-.35)
    d.play(tk, ["5353 5353", "5353 5354"], -13, dull=(2500, 8000), swing=.22, where=.35)
    d.play(bk, ["........"] * 3 + ["....5.7."] + ["........"] * 3 + ["..5.6.8."], -6, dull=(900, 6500), semis=7, swing=.22, where=.4)
    z = level(short(cut(gen(WIND), .1, 1.1), 1.0, .1), -20)
    for b in (7, 15): M.add(d.y, M.pan(eq(z, highs=5200), -.2), d.when((b * 4 + 1.6) * d.b), -12)      # somebody turns the key while the band is quiet
    d.out("drums_pebble", 138, BOX + PEAS + SPOON + M.TICK + M.BLOCK + [WIND], "a cardboard box, a box of peas, two spoons, a ratchet when the key is turned; swung", wet=.12, rt=.35)
if want("drums_brrrr"):          # a waltz on the ice: one, and the two is only leaned on; the bells are on somebody's ankle
    d = M.Drummer(132, 3, 24, 9); be, sk, kk, br, kn = M.kit_of(BELLS, n=.32), M.kit_of(SKATE, n=.42), M.kit_of(M.KICK, n=.45), M.kit_of(M.BRUSH), M.kit_of(M.KNOCK)
    d.play(kk, ["8.....", "6.....", "7.....", "6...4.", "8.....", "6.....", "7...4.", "5....."], -3, dull=(250, 1800), semis=3)
    d.play(be, ["7.4.5.", "6.4.5.", "7.4.5.", "6.4545", "7.4.5.", "6.4.5.", "7.4.5.", "6.4.67"], -4, dull=(4500, 9000), lows=2500, where=.3, length=.3)
    d.play(sk, ["....6.", "......", "....6.", "......", "....6.", "......", "....6.", "..5.7."], -5, dull=(1500, 6500), lows=400, where=-.3, length=.4)
    d.play(br, ["..6.5.", "..6.4.", "..6.5.", "..6.43", "..6.5.", "..6.4.", "..65.4", "..5.6."], -3, dull=(1500, 7500), late=.01, where=.1, lows=200, length=.26)
    d.play(kn, ["......"] * 7 + ["....5."] + ["......"] * 7 + ["..4.6."], -9, dull=(900, 3600), semis=8, where=.45, length=.12)
    d.stir(br, -9, ["645 634 645 634 645 634 645 567"], hi=6500); d.drag(br, (0, 8, 16), -4, 2)
    d.out("drums_brrrr", 132, BELLS + SKATE + M.KICK + M.BRUSH + M.KNOCK, "ankle bells, one long stroke of a skate to every other bar, a soft drum and a brush: a waltz that glides", wet=.3, rt=1.6)

# ---- the beds: one open fifth, held -----------------------------------------------------------------
HOME, HOMECUT = "Xc6aRtHLaI9SvGTTFov2", (11, 55, 5)
def drone(gid, a, b, semis=0, cross=4.0, to=.75, ms=900, lows=32, highs=None, bell=()):
    """the still middle of a held take, moved to where the tune is, pressed level, and laid over its own beginning"""
    x = cut(gen(gid), a, b); x = pitch(x, semis) if semis else x; x = level(eq(x, lows=lows, highs=highs, bell=bell), -20); e = signal.fftconvolve(np.pad((x ** 2).mean(0), int(ms * SR / 1000), mode="reflect"), np.hanning(int(ms * SR / 1000)), "same")[int(ms * SR / 1000):-int(ms * SR / 1000)]; e = np.sqrt(e.clip(1e-12)); return M.even(loop(x * (e.mean() / e) ** to, cross), to, ms)
def wide(y, wet=.5, rt=3.0): return y * .8 + M.hall(y, rt, wet, lo=120)      # a take with both ears alike is put in a room
def bed(name, key, minor, y, ids, why):
    if want(name): M.bed(name, key, minor, y(), ids, why)
bed("bed_pebble", 7, False, lambda: drone("tTvXM8uLBkyn4lo4htWM", 8, 52), ["tTvXM8uLBkyn4lo4htWM"], "a toy room when nobody is in it: G and D, held")
bed("bed_brrrr", 0, False, lambda: drone("Eb6JIc8lJH3BG93n4ziO", 4, 41, 5), ["Eb6JIc8lJH3BG93n4ziO"], "the rink organ's breath with nobody at the keys: C and G, up a fourth from the take")
bed("bed_home", 0, False, lambda: drone(HOME, *HOMECUT), [HOME], "a garden at evening: a cello, a viola and a harmonium on C and G, up a fourth from the take")
bed("bed_camp", 0, False, lambda: wide(drone("JCCoGNmdxoAqzBF1w8Ee", 18, 55)), ["JCCoGNmdxoAqzBF1w8Ee"], "a small warm light by night: C and G, held")
bed("bed_mars", 4, True, lambda: drone("Jr3AUPSqFDkHo6IInV7g", 4, 57, lows=80, bell=[(330, 10, .7), (700, 9, .8)]), ["Jr3AUPSqFDkHo6IInV7g"], "a double bass near the bridge, a steel guitar's one harmonic and a harmonica a long way off: E and B")

# ---- the air, the crowds ----------------------------------------------------------------------------
def air(name, gid, why, amount=.6, over=9, cross=1.5, **q):
    if want(name): x = loop(eq(gen(gid), **q), cross); L.put(name, 0, W.lp(W.tame(W.even(x, amount, 2.0), .5, over)), ids=[gid], why=why, loop=True)
air("air_pebble", "00FxznfZe20RA4h6aZX4", "a child's room at night, carpet, a clock somewhere", over=5, lows=60, highs=7000)
air("air_brrrr", "gAQEuUMsvlTCHw5WvVp8", "thin cold wind over an empty rink", over=7, lows=50, highs=7500)
air("air_home", "EnSdUx49JHcdYZnSFYMC", "a garden in the evening: crickets a long way off and a breath of air", over=7, lows=60, highs=9000)
air("air_camp", "aswLnb2cohGCo9j3oO2c", "a small fire burning low, canvas in a breath of wind", over=4, lows=60, highs=8000)
def crowd(name, gid, why, **q):
    if not want(name): return
    x = W.tame(W.even(eq(loop(gen(gid), 1.0), **q), .8, .5), .6, 6); n = x.shape[1]; x = x + W.roll(x, n / SR * .37) * db(-3)      # the same crowd again from further back, so that no one toy has a voice of his own
    x = min((W.roll(x, .53 * j) for j in range(28)), key=seam); L.put(name, 0, x * (.7 / peak(x)), ids=[gid], why=why, loop=True)
crowd("murmur_pebble", "jjd3uyiGpUYe8IysdDre", "hundreds of small keys running down", lows=300, highs=9000)
if want("murmur_brrrr"):         # a crowd on ice is only a crowd from a long way off: four times itself, round the ring and with left and right changed about, in the open air of the rink
    x = W.tame(W.even(eq(loop(gen("x5hPdvGvaTcxMjwSs2Qz"), 1.0), lows=350, highs=6500, bell=[(3500, -4, .8)]), .9, .4), .8, 3); n = x.shape[1]
    for s, d, turned in ((.37, -1, 1), (.61, -2, 0), (.83, -3, 1)): x = x + np.roll(x[::-1] if turned else x, int(n * s), 1) * db(d) * .6
    h = M.hall(x, rt=1.1, wet=1.0, lo=350, hi=5000); x = x + h * .35 * np.sqrt((x ** 2).mean() / (h ** 2).mean()); x = W.tame(x, .7, 4)
    x = min((W.roll(x, .53 * j) for j in range(28)), key=seam); L.put("murmur_brrrr", 0, x * (.7 / peak(x)), ids=["x5hPdvGvaTcxMjwSs2Qz"], why="claws and blades on ice, dozens of them, far off", loop=True)

# ---- his boots --------------------------------------------------------------------------------------
def steps(name, gids, n, why, half, skip=(), **q):
    """eight of a kind: every step of four takes, and of those the eight that are most like all the others"""
    if not want(name): return
    c = []
    for g in gids:
        x = eq(gen(g), lows=q.get("lows", 90)); e = env(x, 6); i = np.nonzero(e > e.max() * db(-12))[0]; s = [i[0]] + [b for a, b in zip(i[:-1], i[1:]) if b - a > .16 * SR]
        for t in s:
            if t + (n + .1) * SR > x.shape[1] or (g, round(t / SR, 2)) in skip: continue
            z = cut(x, max(0, t / SR - .04), t / SR + n + .1); o = onset(z, -20); o = max(o, np.argmax(env(z[:, :int((o + n) * SR)], 8)) / SR - .03); z = cut(z, max(0, o - .0015))[:, :int(n * SR)]; f = facts(z)
            if np.argmax(env(decay(eq(z, highs=q.get("highs")), half), 2)) > .05 * SR: continue      # it swells instead of landing
            c.append((g, t / SR, z, np.array([f["loud"] / 6, np.log2(f["centre"]), np.log2(f["high"])])))
    v = np.array([k[3] for k in c]); d = np.abs(v - np.median(v, 0)).sum(1); keep = sorted(np.argsort(d)[:8])
    for i, k in enumerate(keep):
        g, t, z, _ = c[k]; y = short(tidy(fade(decay(eq(z, highs=q.get("highs"), bell=q.get("bell", ())), half), head=q.get("head", .002)), tail=.05), n, n * .5); L.put(name, i, y, ids=[g], why=f"{why} (at {t:.2f} s)")
steps("step_pebble", ["xCxWlFYYKyTFcNYJyjyC", "sfbABtnd0pLBFthCMCeO", "EljViB4n6vklrcmAn72s", "MFAmfuhBxb76vYWcMWTc"], .13, "one small boot on a toy-box lid", .03, lows=170, highs=5000, bell=[(170, -6, 1), (520, 7, .8), (1500, 11, .7)])
steps("step_brrrr", ["M2OPfwOt5yOnulw7vtCY", "AyT5tC73WFhXCdYnUcbs", "xWTlDXlbUGWZolV4b399", "MWACauePWxbHJJNWILaB"], .15, "one small boot in thin snow over ice", .045, lows=200, highs=7000, head=.004)
steps("step_home", ["hD1YFml6WrCU8k5pE0tO", "qlnXSAYtuQgfrTgYsD7R", "T2YztZ4SMXWRMlxMKnFa", "xPgUJp1k1SxiUfyJL3XX"], .22, "one small boot in the grass", .12, lows=60, highs=6000, head=.02, bell=[(180, 6, .7), (3000, -4, .7)])
steps("step_camp", ["4IDAqYiDzEuAnZP7ZPmQ", "0wW7PT530pcMHatdiRQ6", "hrHIm0uPF6SjaRnkT62p", "jDTKeVBzthZ8ukUVad3W"], .14, "one small boot on trodden earth", .035, highs=3500)
if not ONLY: L.done()
