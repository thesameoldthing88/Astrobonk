"""music.py: the MUSIC lane, cut again from nothing: fights, bosses, drums, beds, static, shop.   (venv/bin/python cut/music.py [name ...])"""
import sys, os; sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from kit import *
ONLY = set(sys.argv[1:])
L = Lane("music")

# ---- the bar line -----------------------------------------------------------------------------
def frames(bpm, beats, n): return int(round(n * beats * 60 / bpm * SR))
def ring(x, bpm, beats, a, b, lag=0.0, cross=0.09, how="over"):
    """bars a..b of a piece whose bar 0 begins `lag` seconds in, made into a ring of exactly (b-a) bars.
    over: the last bar runs on over the first beat while it fades (the new beat is the old piece's own next beat, for joins where both agree);
    under: the bar before `a` fades in under the end of the last one, so that the first beat is a's own (for joins between different sections)."""
    s = int(round((lag + a * beats * 60 / bpm) * SR)); n = frames(bpm, beats, b - a); c = int(cross * SR)
    if how == "over": y = loop(x[:, s:s + n + c], cross)
    else:
        y = x[:, s:s + n].copy(); w = np.linspace(0, np.pi / 2, c); pre = x[:, s - c:s]; y[:, -c:] = y[:, -c:] * np.cos(w) + pre * np.sin(w)
    assert y.shape[1] == n, (y.shape, n); return y
def room(x, dip=-2.0, top=0.0):
    """leave the middle to the fight: a wide shallow dip where things are being hit; nothing under 30 Hz; peak -1 dBFS"""
    y = signal.sosfiltfilt(signal.butter(1, 28, "high", fs=SR, output="sos"), x)
    y = eq(y, bell=[(2300, dip, 0.6)] + ([(9000, top, 0.5)] if top else [])); return y
def wrap(f, x, pad=0.5):
    """a filter that does not know the audio goes round would leave a step at the join: let it run in from the end"""
    n = int(pad * SR); return f(np.concatenate([x[:, -n:], x, x[:, :n]], 1))[:, n:-n]
def top(x): return x * (0.89 / peak(x))
def straighten(x, bpm, semis=0.0, start=131):
    """a band that breathes, laid on an exact grid: every beat found, the tempo curve smoothed, and the whole take stretched by it"""
    import librosa, tempfile
    m = x.mean(0); hop = 128; on = librosa.onset.onset_strength(y=m, sr=SR, hop_length=hop, n_fft=1024); on = np.maximum(on - signal.medfilt(on, 301), 0)
    _, b = librosa.beat.beat_track(onset_envelope=on, sr=SR, hop_length=hop, bpm=start, tightness=300, trim=False); b = b * hop / SR; b = b[b < 112]
    s = signal.savgol_filter(b, 17, 2); r = np.diff(s) * bpm / 60
    with tempfile.NamedTemporaryFile("w", suffix=".txt", delete=False) as f: f.write(";\n".join(f"{t - s[0]:.4f} rubberband tempo {q:.6f}" for t, q in zip(s[:-1], r)) + ";")
    y = ff(x[:, int(s[0] * SR):], f"asetnsamples=n=256,asendcmd=f={f.name},rubberband=tempo={r[0]:.6f}:pitch={2 ** (semis / 12):.8f}:transients=crisp:pitchq=quality"); os.unlink(f.name); return y
def carry(y, dB=-9.0, rt=1.1):
    """what the last beat leaves hanging in the room, laid over the first one, so that a chord does not stop dead at the join"""
    k = int(.7 * SR); r = np.random.default_rng(9); t = np.arange(int(rt * SR)) / SR; h = r.normal(0, 1, (2, len(t))) * 10 ** (-3 * t / rt); h = signal.sosfilt(signal.butter(2, [160, 6000], "band", fs=SR, output="sos"), h); h /= np.sqrt((h ** 2).sum(1, keepdims=True))
    z = y[:, -k:] * np.linspace(0, 1, k); z = np.stack([signal.fftconvolve(z[c], h[c])[k:] for c in (0, 1)]); y = y.copy(); y[:, :z.shape[1]] += z * db(dB) * 1.0; return y
def song(name, take, gid, bpm, beats, a, b, lag, key, minor=True, how="over", cross=0.09, semis=0, dip=-2.0, hi=0.0, bell=(), src=None, why="", head=None, tail=None, **more):
    """head: the bar of the take at which the file begins (the ring may be entered anywhere); tail: dB of room carried over the join"""
    if ONLY and name not in ONLY and f"{name}_{take}" not in ONLY: return
    x = gen(gid) if src is None else src(gen(gid))
    if semis: x = pitch(x, semis)
    y = ring(x, bpm, beats, a, b, lag, cross, how)
    if tail is not None: y = carry(y, tail)
    if head is not None: y = np.roll(y, -frames(bpm, beats, head - a), 1)
    y = wrap(lambda z: eq(room(z, dip, hi), bell=bell), y)
    L.put(name, take, top(y), ids=[gid], why=why, loop=True, bpm=bpm, beats=beats, bars=b - a, key=key, minor=minor, quality=5, **more)

# ---- the riots --------------------------------------------------------------------------------
# (the first take of fight_moon, and bed_mars, were recorded again in the second session: music2.py delivers them. Only by name are the old ones cut.)
if ONLY & {"fight_moon", "fight_moon_0"}: song("fight_moon", 0, "s0BU8q1Kt2NXewR7w1EW", 124, 4, 6, 42, 0.006, 2, head=8, tail=-10, why="fuzz guitar, handclaps, organ and a theremin lead; a real band with a stomping backbeat")
song("fight_moon", 1, "56tYqxdhJWj2xuhp5Q3F", 124, 4, 20, 56, 0.000, 2, head=28, bell=[(110, 3, .7), (280, 1.5, .8), (5200, -2.5, .6)], why="the spacier one: theremin tune, music box, claps, brass; Dm Dm Am C")
song("fight_mars", 0, "9VLFfYFPQ9Y4CdXnhVxC", 132, 4, 1, 49, -0.008, 4, head=12, bell=[(270, -2.5, .8), (75, 1, .8)], why="whistle and baritone guitar over galloping toms, a one-bar stop in the middle")
song("fight_mars", 1, "3cebmuLBOFaDGKTLrlGr", 132, 4, 28, 56, -0.006, 4, bell=[(130, 2, .7), (6500, -1.5, .6)], src=lambda x: straighten(x, 132, 2), why="surf-western gallop, the whistle has the tune; straightened to the grid and up two semitones")
song("fight_dark", 0, "G6BJsotHkJz2I9sCbv47", 168, 3, 38, 102, 0.005, 0, head=80, why="creeps for eight bars, then gallops: pizzicato, xylophone, full orchestra")
song("fight_dark", 1, "ERQiYRSxr80cflLdMJgW", 168, 3, 53, 101, 0.004, 0, head=81, semis=3, bell=[(110, 3, .7), (260, 1.5, .8)], why="accordion waltz, up three semitones")
song("boss_worm", 0, "XVzcSBnuCAoGu0g3hztT", 140, 4, 8, 48, 0.001, 0, minor=False, bell=[(190, -3, .8), (420, -1.5, 1), (1400, 1, .8)], why="tuba and trombone riff, drums, organ stabs, wood blocks")
song("boss_judge", 0, "BU8yjP3cFLcNcAh4x0tR", 136, 4, 8, 48, 0.031, 9, head=43, why="pipe organ and sneering brass, gavel, male choir")

# ---- things that go round by themselves: everything below is laid on a ring, so there is no join at all ---------------
def want(name): return not ONLY or name in ONLY or f"{name}_0" in ONLY
def add(ring_, x, at, dB=0.0):
    """lay x on the ring at `at` seconds; what runs over the end comes in again at the beginning"""
    n = ring_.shape[1]; i = np.arange(x.shape[1]) + int(round(at * SR)); np.add.at(ring_[0], i % n, x[0] * db(dB)); np.add.at(ring_[1], i % n, x[1] * db(dB))
def hall(x, rt=2.6, wet=1.0, lo=180, hi=4200, pre=0.02, seed=3):
    """a dark hall that is also a ring"""
    n = x.shape[1]; k = min(n, int(rt * 1.4 * SR)); r = np.random.default_rng(seed); t = np.arange(k) / SR
    h = r.normal(0, 1, (2, k)) * 10 ** (-3 * t / rt) * np.minimum(1, t / 0.03); h = signal.sosfilt(signal.butter(2, [lo, hi], "band", fs=SR, output="sos"), h); h /= np.sqrt((h ** 2).sum(1, keepdims=True))
    H = np.zeros((2, n)); p = int(pre * SR); H[:, p:k] = h[:, :k - p]; return np.fft.irfft(np.fft.rfft(x) * np.fft.rfft(H), n) * wet
def turn(x, f, pad=1.0): return wrap(f, x, pad)
def swell(n, turns, depth, phase=0.0):
    """a slow breath of +-depth dB that comes round a whole number of times"""
    return db(depth * np.sin(2 * np.pi * (turns * np.arange(n) / n + phase)))
def steady(x, w=1.9, skip=0.5):
    """the stretch of a held note where the level moves least"""
    e = 20 * np.log10(env(x, 60) + 1e-6); n = int(w * SR); a = int((onset(x, -25) + skip) * SR); c = [(e[i:i + n].std() + .3 * max(0, e.max() - 9 - e[i:i + n].mean()), i) for i in range(a, max(a + 1, x.shape[1] - n - int(.25 * SR)), 2000)]
    i = min(c)[1]; return x[:, i:i + n]
def held(gid, midi, n, seed=0, w=1.9, near=None, cents=0.0):
    """a note held for as long as you like: grains of its steadiest stretch, tuned, laid over each other in phase, on a ring of n frames"""
    x = steady(gen(gid), w); e = signal.fftconvolve(np.abs(x).mean(0), np.ones(13230) / 13230, "same"); x = x / np.maximum(e, e.max() * .3)
    p, _ = root(np.concatenate([x[:, :1], x], 1)); assert p, gid
    if near is not None and abs(p - near) > 1.5: p = near + (p - near + 6) % 12 - 6        # an octave slip of the pitch finder
    x = varispeed(x, midi + cents / 100 - p); per = int(SR / (440 * 2 ** ((midi - 69) / 12))) * 2; r = np.random.default_rng(seed); M = x.shape[1]
    k = int(np.ceil(2 * n / (M * .72))); hop = n / k; G = int(2 * hop); win = signal.windows.hann(G, sym=False); y = np.zeros((2, n)); room_ = M - G - per
    for j in range(k):
        at = int(j * hop); o = int(r.integers(0, max(1, room_)))
        if j:                                                                                # slide the grain until it agrees with what is there
            have = y[:, (at + np.arange(int(hop))) % n].mean(0); m = x.mean(0); c = [float((have * m[o + q:o + q + len(have)]).sum()) for q in range(0, per, max(1, per // 60))]; o += int(np.argmax(c)) * max(1, per // 60)
        y[:, (at + np.arange(G)) % n] += x[:, o:o + G] * win
    return y / np.sqrt((y ** 2).mean())
def pan(x, p): return np.stack([x[0] * np.cos((p + 1) * np.pi / 4), x[1] * np.sin((p + 1) * np.pi / 4)]) * 1.414
def events(gid, gap=0.10, floor=-26, n=0.3):
    """the separate little hits of a take, each trimmed and brought to one loudness"""
    x = gen(gid); e = env(x, 4); hot = e > e.max() * db(floor); i = np.nonzero(hot)[0]; s = [i[0]] + [b for a, b in zip(i[:-1], i[1:]) if b - a > gap * SR]; out = []
    for q in s:
        z = x[:, max(0, q - 60):q + int(n * SR)]
        if z.shape[1] > .03 * SR: z = fade(z, .0008, min(.08, z.shape[1] / SR * .6)); out.append(level(z, -20))
    return out

# ---- half awake: one drummer, only wood, skin, seeds and brushes ---------------------------------
BLOCK, GOURD, BRUSH, GRIT, TICK = ["ka0CvkukKx8NJiV3Caij", "b0oPFPKyyYiqqlDOSiwW", "wsUJiFUl7o5NtT3kL1pc"], ["zbA4iod13JXreubT1XLe", "qFPJRA7qI31yOwMcKrbI", "Kdf77RQqHD51mmoZ2HzP"], ["qYCIJnBk2YMU4wXy0AfL", "N850Y2FgYjDQPLiVz9a1", "41FyrXKRfU5ftJBRTRy0"], ["3piBfnf3Kqdr3ryNOkv7"], ["TcV0MxrPtFB46phRLlY4", "rQh9RbXS3STjv0skAGXL", "6SgZZUGuj2RZpPfTx1zQ"]
ANVIL, KICK, KNOCK = ["CVtH3PK3SYFRTYEezIfM", "vk7dXdZtQSAdTTp54nKC"], ["PKsTtRbBbMdCVqfaZ4Dn", "yzpZWbMp6uIwJlBWKMHU"], ["TCp5KNgzViWmzM4pj4yf", "2CvL4lyeJnQqECuk2XCS"]
def kit_of(ids, **k): return [h for g in ids for h in events(g, **k)]
class Drummer:
    """one person and what is within reach of his hands. The time is his (it leans and comes back, and everything he plays leans with it), a soft
    stroke is duller than a hard one, no stroke is the last one again, and he plays what is written: bars is the whole loop, 1-9 is how hard"""
    def __init__(self, bpm, beats, bars, seed):
        self.b, self.beats, self.bars, self.n = 60 / bpm, beats, bars, frames(bpm, beats, bars); self.y = np.zeros((2, self.n)); self.r = np.random.default_rng(seed); r = self.r
        self.lean = [(k, r.uniform(.002, .006), r.uniform(0, 6.28)) for k in (1, 2, 3, 5, 7, 11, 17)]
    def when(self, t): return t + sum(a * (np.sin(6.2832 * k * t / (self.n / SR) + p) - np.sin(p)) for k, a, p in self.lean)
    def play(self, hits, bars, dB, step=2, late=0.0, dull=(900, 9000), where=0.0, lows=None, semis=0.0, length=None, swing=0.0, tail=.5):
        bars = [b.replace(" ", "") for b in bars]; last = -1; r = self.r
        for b in range(self.bars):
            for k, c in enumerate(bars[b % len(bars)]):
                if c == ".": continue
                v = np.clip(int(c) / 9 + r.normal(0, .035), .08, 1); i = int(r.integers(len(hits))); i = (i + 1) % len(hits) if i == last else i; last = i
                h = varispeed(hits[i], semis + r.normal(0, .3)); h = eq(h, lows=lows, bell=[(float(np.exp(r.uniform(6.2, 8.2))), r.normal(0, 2.5), 1.0), (300, -3, .8)], highs=float(dull[0] * (dull[1] / dull[0]) ** v)); h = level(h, -20)
                if length: h = short(h, length * (.7 + .5 * v), tail=length * tail)
                t = (b * self.beats + (k + (swing if k % 2 else 0)) / step) * self.b; t = self.when(t) + late + (max(-.004, r.normal(.004, .008)) if b or k else 0)
                add(self.y, pan(h, where + r.uniform(-.08, .08)), t, dB + 26 * np.log10(v))
        return self
    def stir(self, hits, dB, curve, where=0.2, lo=500, hi=6500, g=.11):
        """a brush that never leaves the skin: little pieces of the ends of its strokes, one over the other. curve: how hard, a sign for every beat, the loop round"""
        r = self.r; w = [h[:, int(.025 * SR):int((.025 + g) * SR)] for h in hits if h.shape[1] > (.03 + g) * SR]; w = [level(eq(x, lows=lo, highs=hi), -20) * signal.windows.hann(x.shape[1]) for x in w]; y = np.zeros((2, self.n)); hop = int(g / 6 * SR)
        for i in range(self.n // hop): add(y, pan(varispeed(w[int(r.integers(len(w)))], r.uniform(-2, 2)), where + .35 * np.sin(6.2832 * i * hop / SR / (self.b * 2))), i * hop / SR + r.uniform(0, g / 8))
        curve = "".join(curve).replace(" ", ""); m = self.bars * self.beats; p = np.arange(self.n) / SR / self.b; v = np.array([(int(c) if c != "." else 0) / 9 for c in (curve * m)[:m]] ); i = np.floor(p).astype(int) % m; f = p % 1
        e = v[i] * (.45 + .55 * np.sin(np.pi * np.clip(f * 1.1, 0, 1)) ** 2); k = int(.03 * SR); e = signal.fftconvolve(np.pad(e, k, mode="wrap"), np.hanning(k) / np.hanning(k).sum(), "same")[k:-k]; self.y += level(y, -20) * e * db(dB); return self
    def drag(self, hits, at, dB, beats=1.0, lo=400, hi=7000, g=.11):
        """a brush drawn across the skin into the next bar, louder all the way: at = the bars it leads into (0 is the join)"""
        w = Drummer(60 / self.b, 1, 5, 9).stir(hits, 0, "9", lo=lo, hi=hi, where=0, g=g).y
        for b in at:
            n = int(beats * self.b * SR); o = int(.14 * SR); s = int(self.r.integers(0, w.shape[1] - n - o)); u = np.concatenate([np.linspace(0, 1, n) ** 2.2, np.linspace(1, 0, o) ** 2.5]); add(self.y, pan(level(w[:, s:s + n + o], -20) * u, .2), self.when(b * self.beats * self.b) - n / SR, dB)
        return self
    def out(self, name, bpm, ids, why, wet=.16, rt=.6, lows=35, warm=0.0):
        y = self.y
        if warm: y = turn(y, lambda z: drive(z, warm) * peak(z))
        y = turn(y + hall(y, rt, wet, lo=350, hi=5500), lambda z: eq(z, lows=lows)); L.put(name, 0, top(y), ids=ids, why=why, loop=True, bpm=bpm, beats=self.beats, bars=self.bars, quality=5)
if want("drums_moon"):
    d = Drummer(124, 4, 16, 4); br, bk, kk, go, tk = kit_of(BRUSH), kit_of(BLOCK), kit_of(KICK, n=.45), kit_of(GOURD), kit_of(TICK, n=.05)
    d.play(kk, ["7... ..5.", "6..4 ....", "7... ..5.", "6..4 5...", "7... ..5.", "6..4 ....", "7... ..5.", "7..5 ...4", "7... ..5.", "6..4 ....", "7... 5.5.", "6..4 ....", "7... ..5.", "6..4 ....", "7... ..5.", "7..5 5.45"], 0, dull=(250, 2500), semis=5, late=.002)
    d.play(br, ["..6. ..7.", "..6. ..74", "..6. ..7.", ".36. ..7.", "..6. ..7.", "..6. .47.", "..6. ..7.", "..6. ..53", "..6. ..7.", "..6. ..74", ".36. ..7.", "..6. ..7.", "..6. .47.", "..6. ..7.", "..6. ..7.", "..6. .345"], -2, dull=(1500, 9500), late=.009, where=.15, lows=180, length=.26)
    d.play(bk, ["6.3. 5.36", "6.3. 5...", "6.3. 5.36", "..5. 3.6.", "6.3. 5.36", "6.3. 5...", "6.3. 5.36", ".... ....", "6.3. 5.36", "6.35 5...", "6.3. 5.36", "..5. 356.", "6.3. 5.36", "6.3. 5...", "6.35 5.36", "...5 .6.."], -5, dull=(900, 6500), semis=2, where=-.35, late=-.002)
    d.play(go, [".... ....", ".... ....", ".... ....", ".... ..46", ".... ....", ".... ....", ".... ....", "..5. 6.76", "5... ....", ".... ....", ".... ....", ".... .4.6", ".... ....", ".... ....", ".... ....", ".56. 7678"], -1, dull=(700, 3200), semis=-7, where=.3, lows=90)
    d.play(tk, ["5.3.4.3. 5.3.4.33"], -13, step=4, dull=(2500, 9000), where=-.1)
    d.stir(br, -10, ["6757 6757 6757 6758 6757 6757 6757 7678 5646 6757 6757 6758 6757 6757 6757 7789"]); d.drag(br, (0, 8), -3, 1.5)
    d.out("drums_moon", 124, BLOCK + GOURD + BRUSH + KICK + TICK, "clockwork wood blocks, a brush that never leaves the skin, a soft kick, a gourd that answers every fourth bar")
if want("drums_mars"):
    g = "qq8bj6rZOp3IHdmECo4C"; d = Drummer(132, 4, 16, 7); foot = [h for i, h in enumerate(events(g, n=.4)) if i % 3 == 0][:14]; go, gr, kn, bk = kit_of(GOURD), kit_of(GRIT, n=.12), kit_of(KNOCK), kit_of(BLOCK)
    d.play(foot, ["7...5...", "7.....4.", "7...5...", "7...5..4", "7...5...", "7.....4.", "7...5...", "7..4....", "7...5...", "7.....4.", "7...5..4", "7...5...", "7...5...", "7.....4.", "7...5...", "7...5.56"], -1, dull=(300, 2600), lows=45)
    d.play(go, ["5..3 7..4 5..3 7...", "5..3 7..4 5.35 7...", "5..3 7..4 5..3 7..4", "5..3 7... ..35 6.54", "5..3 7..4 5..3 7...", "5..3 7..4 5.35 7.3.", "5..3 7..4 5..3 7...", "5... 6... .357 6543", "6..3 7..4 5..3 7...", "5..3 7..4 5.35 7...", "5..3 7..4 5..3 7..4", "5..3 7... ..35 6.54", "5..3 7..4 5..3 7...", "5..3 7..4 5.35 7.3.", "5..3 7.34 5..3 7.34", "5.35 6.56 5657 6778"], 0, step=4, dull=(500, 5200), semis=-6, where=-.2, lows=110)
    d.play(gr, ["5364 5364", "5364 5364", "5364 5364", "5364 5366"], -6, dull=(3000, 9000), where=.4, lows=1200, length=.12, late=.006)
    d.play(kn, [".... ....", ".... ..6.", ".... ....", "...5 ..6.", ".... ....", ".... ..6.", ".... ....", ".... ....", ".... ....", ".... ..6.", ".... ....", "...5 ..6.", ".... ....", ".... ..65", ".... ....", ".... ...."], -4, dull=(900, 5000), semis=-3, where=.25)
    d.play(bk, ["................"] * 7 + ["......5...5.4..."] + ["................"] * 7 + ["........5.456.6."], -7, step=4, dull=(900, 6000), semis=6, where=-.45)
    d.stir(gr, -13, ["5455 5455 5455 5456 5455 5455 5455 6667 5455 5455 5455 5456 5455 5455 5455 6789"], where=.3, lo=1500, hi=8000, g=.09); d.drag(gr, (0, 8), -5, 2, lo=1500, hi=8000, g=.09)
    far = np.zeros((2, d.n)); a = Drummer(132, 4, 16, 8); a.play(kit_of(ANVIL, n=.33), ["......7.", "........", "........", "........", "........", "..6...8.", "........", "........", "......7.", "........", "........", "....6...", "........", "........", "......8.", "........"], -9, semis=3, dull=(3000, 5000), lows=500, where=.5); d.y += turn(a.y, lambda z: eq(z, highs=1800)) * .12 + hall(a.y, 2.6, 1.0, lo=300, hi=2600, pre=.05)
    d.out("drums_mars", 132, [g] + GOURD + KNOCK + GRIT + BLOCK + ANVIL, "a foot on a floorboard, a hand drum's lazy gallop, seeds, an anvil far away", lows=42)
if want("drums_dark"):
    d = Drummer(168, 3, 32, 5); br, kk, kn, tk, go = kit_of(BRUSH), kit_of(KICK, n=.45), kit_of(KNOCK), kit_of(TICK, n=.05), kit_of(GOURD)
    d.play(kk, ["8.....", "6.....", "7.....", "6.....", "8.....", "6.....", "7...3.", "5.....", "8.....", "6.....", "7.....", "6....3", "8.....", "6.....", "7.....", "5..4.."], 0, dull=(250, 1800), semis=4)
    d.play(br, ["..6.5.", "..6.4.", "..6.5.", "..6.43", "..6.5.", "..6.4.", "..65.4", "..5.6.", "..6.5.", "..6.4.", "..6.5.", "..6.43", "..6.5.", "..6.4.", ".36.5.", "..6..."], -1, dull=(1500, 8000), late=.012, where=.15, lows=200, length=.26)
    d.play(tk, ["5.....", "......", "5...3.", "......"], -11, dull=(1800, 6000), semis=-6, where=-.3)
    d.play(kn, ["............"] * 3 + ["....4.4.5..."] + ["............"] * 3 + ["....4.4.5.4."] + ["............"] * 7 + ["4.5.4.6.4.5."], -8, step=4, dull=(900, 3600), semis=5, where=.4, length=.12)
    d.play(go, ["......"] * 7 + ["....5."] + ["......"] * 7 + ["..5.6."] + ["......"] * 7 + ["....5."] + ["......"] * 6 + ["....4.", "5.6.7."], -4, dull=(600, 2200), semis=-6, where=-.4, lows=110)
    d.stir(br, -7, ["467 456 467 456 467 456 467 678 456 456 467 456 467 456 467 578"], hi=5500); d.drag(br, (0, 8, 16, 24), -4, 2)
    d.out("drums_dark", 168, BRUSH + KICK + TICK + KNOCK + GOURD, "a waltz for one brush: soft drum, a clock that ticks, bones answering at the ends of the lines", wet=.3, rt=1.5)

# ---- shop -------------------------------------------------------------------------------------
if want("shop"):
    g = "dVWcN9FtgOz6So8SaSXJ"; y = wrap(lambda z: room(z, 0.0), carry(ring(gen(g), 96, 4, 0, 16, 0.008), -7))
    L.put("shop", 0, top(y), ids=[g], why="dirty organ, plucked bass, finger snaps, growling low brass; sparse eight bars, then fuller eight", loop=True, bpm=96, beats=4, bars=16, key=2, minor=False, quality=5)

# ---- the beds: one open fifth, held ------------------------------------------------------------
def bed(name, key, minor, y, ids, why): L.put(name, 0, top(turn(y, lambda z: eq(z, lows=32))), ids=ids, why=why, loop=True, key=key, minor=minor, quality=5)
def layer(y, gid, midi, dB, seed, turns=1, depth=1.5, lows=None, highs=None, where=0.0, near=None, cents=4.0, w=1.9):
    """one voice of a bed, twice, a hair apart, left and right"""
    n = y.shape[1]
    for s, p in ((-1, -.45), (1, .45)):
        z = held(gid, midi, n, seed * 10 + s, w, near, s * cents) * swell(n, turns, depth, seed * .37 + s * .11)
        if lows or highs: z = turn(z, lambda v: eq(v, lows=lows, highs=highs))
        y += pan(z, where + p) * db(dB) * .1
STR = {36: "FW4xM88i3pohBlrLsXOM", 48: "Q2RTFIvFmcEsgCDR8Wnz", 60: "uvFQ3RVTLisSUGSLnT4d"}
GLASS = ["Cb7HdDHW5KVkrgPBA7MC", "v79GVXZ6PjosNZwCMfoX", "XmG8cr9I31qYcXC1VZRa", "sMlJudsAfZFQhLF0Lez8"]
def sine(y, gid, midi, dB, seed, turns, depth, cents=3.0, where=0.0):
    """only the lowest partial of a rubbed bronze bowl: a glass tone, and none of the metal's own crooked overtones"""
    f = 440 * 2 ** ((midi - 69) / 12); layer(y, gid, midi, dB, seed, turns, depth, lows=f * .75, highs=f * 1.25, near=60, cents=cents, w=1.5, where=where)
def even(y, to=0.75, ms=500):
    """take the flutter out of a held chord"""
    n = y.shape[1]; k = int(ms / 1000 * SR); w = signal.windows.hann(k); w /= w.sum(); e = np.sqrt(signal.fftconvolve(np.pad((y ** 2).mean(0), k, mode="wrap"), w, "same")[k:-k].clip(1e-12)); return y * (e.mean() / e) ** to
if want("bed_title"):
    n = int(36 * SR); y = np.zeros((2, n)); layer(y, STR[36], 36, -3, 1, 2, 1.0, highs=600); layer(y, STR[48], 48, -4, 2, 3, 1.5, highs=1800); layer(y, STR[60], 55, -8, 3, 2, 2.0, highs=2000); layer(y, "QjV47NEe88Cd2YzE1ti4", 60, -13, 4, 3, 2.5, highs=1800)
    y = even(y); y = turn(y, lambda z: eq(z, bell=[(330, -4, 4)])); air = ring(gen("XNhrFFFMM09w7RJuhmuS"), 60, 1, 1, 27, 0, 1.0); air = loop(np.concatenate([air, air], 1)[:, :n + SR], 1.0); y = level(y, -20) + level(turn(air, lambda z: eq(z, lows=300, highs=2500)), -47)
    y = y + hall(y, 3.2, .45); bed("bed_title", 0, False, y, list(STR.values()) + ["QjV47NEe88Cd2YzE1ti4", "XNhrFFFMM09w7RJuhmuS"], "slow warm strings on C and G, a hushed choir far behind, a breath of air")
if want("bed_moon"):
    n = int(34 * SR); y = np.zeros((2, n)); layer(y, STR[36], 38, -6, 3, 1, 1.5, highs=260); layer(y, STR[48], 50, -10, 8, 2, 1.5, highs=420)
    sine(y, GLASS[0], 50, -6, 1, 2, 2); sine(y, GLASS[1], 57, -8, 2, 3, 2); sine(y, GLASS[0], 62, -10, 4, 3, 3, where=-.3); sine(y, GLASS[1], 69, -14, 5, 2, 4, where=.3); sine(y, GLASS[3], 74, -20, 6, 5, 6)
    y = even(y); y = y * .6 + hall(y, 4.0, .8, lo=120); bed("bed_moon", 2, True, y, [STR[36], STR[48]] + GLASS[:2] + GLASS[3:], "a glassy pad on D and A, distant")
if ONLY & {"bed_mars", "bed_mars_0"}:
    n = int(36 * SR); y = np.zeros((2, n)); layer(y, STR[36], 40, -3, 1, 2, 1.5, highs=230); layer(y, STR[48], 47, -8, 2, 3, 2.5, highs=420); layer(y, STR[36], 28, -10, 3, 1, 2, highs=200); layer(y, STR[48], 52, -11, 4, 2, 3, highs=360)
    y = turn(even(y), lambda z: eq(z, bell=[(207.6, -8, 6), (415.3, -10, 5)])); w = gen("tSCSqQvPReh49WbEYqFR"); w = ring(w, 60, 1, 1, 27, 0, 1.5); w = loop(np.concatenate([w, w], 1)[:, :n + 2 * SR], 2.0); y = level(y, -20) + level(turn(w, lambda z: eq(z, lows=140, highs=900, bell=[(330, 8, 3)])), -31)
    tw = np.zeros((2, n))
    for t, gid, to, d in ((3.0, "TiMauwnM0JYo4tq6WCUW", 52, 0), (12.5, "TiMauwnM0JYo4tq6WCUW", 59, -4), (21.0, "TiMauwnM0JYo4tq6WCUW", 52, -2), (30.0, "5e3iFNCpEpXSr7NGgxNA", 40, -4)):
        z = trim(gen(gid)); pp, _ = root(z); z = fade(varispeed(z, to - pp), .002, .8); add(tw, level(eq(z, lows=70, highs=2600), -30), t, d)
    y = y + tw * .4 + hall(tw, 3.5, 1.3) + hall(y, 2.5, .3); bed("bed_mars", 4, True, y, list(STR.values()) + ["tSCSqQvPReh49WbEYqFR", "TiMauwnM0JYo4tq6WCUW", "5e3iFNCpEpXSr7NGgxNA"], "a low drone like wind on E and B, a tremolo guitar a mile away")
if want("bed_dark"):
    n = int(38 * SR); y = np.zeros((2, n)); layer(y, "mUquenQLqxipLylTpnM7", 48, -5, 1, 2, 3.5, highs=1500, near=48, cents=6); layer(y, "S0gPBwEQmJm7Ytfr2NO5", 55, -9, 2, 3, 4.5, highs=1600, near=60, cents=8); layer(y, STR[36], 36, -5, 3, 1, 2.5, highs=200)
    layer(y, "VdkaZW5KxpZPiFoCu7R7", 60, -11, 6, 5, 6, highs=2200, near=60, cents=7, w=2.6); layer(y, STR[36], 43, -12, 8, 3, 4, highs=300)
    y = turn(even(y, .5), lambda z: eq(z, bell=[(329, -11, 5), (480, -3, 1), (655, -12, 5), (1310, -8, 5), (2100, -4, .7)])); sine(y, GLASS[2], 72, -16, 4, 4, 7, cents=8, where=-.4); sine(y, GLASS[3], 79, -20, 5, 3, 8, cents=9, where=.4); sine(y, GLASS[3], 84, -25, 9, 5, 9, cents=11, where=.1)
    y = y * .6 + hall(y, 4.5, .9, lo=130); bed("bed_dark", 0, True, y, ["mUquenQLqxipLylTpnM7", "S0gPBwEQmJm7Ytfr2NO5", "VdkaZW5KxpZPiFoCu7R7", STR[36]] + GLASS[2:], "choir and rubbed glass on C and G, breathing in and out of each other")

# ---- the Static -------------------------------------------------------------------------------
def bend(x, semis):
    """tape speed that changes as it goes: semis is a curve as long as you like"""
    c = np.interp(np.linspace(0, 1, x.shape[1]), np.linspace(0, 1, len(semis)), semis); t = np.cumsum(2 ** (c / 12)); t = t[t < x.shape[1] - 2]; i = np.arange(x.shape[1]); return np.stack([np.interp(t, i, v) for v in x])
if want("static"):
    n = int(60 * SR); r = np.random.default_rng(11); y = np.zeros((2, n)); far = np.zeros((2, n)); BOX = ["KnJbBJ3gcCXVRw2ZfFAu", "oN9Q6uMX1XtqjeJLDPIu", "X3LUklOVRdH6V6Mro7Qz"]
    for g, t, s in zip(BOX, (1.0, 20.5, 41.0), (-12, -15, -13)):                              # a music box, backwards, at half the speed, sagging
        z = trim(gen(g))[:, ::-1]; z = bend(varispeed(eq(z, lows=200), s), np.r_[0, r.normal(0, .35, 14), -2.5]); z = fade(z, .3, .4); z = level(z, -20); add(y, pan(z, r.uniform(-.4, .4)), t, -3); add(far, z, t, -4)
    for g, t, s in zip(["OgMl948lag8vqLAyag9t", "uuj37L7kX2au0egmuVeO", "Fo8kNe8xbI0JD7Xqffde"], (9.0, 29.5, 48.0), (-22, -26, -19)):          # metal, bowed by nobody
        z = level(fade(eq(varispeed(gen(g), s), lows=70, highs=1800), 2.0, 3.0), -20); add(y, pan(z, r.uniform(-.7, .7)), t, -13); add(far, z, t, -6)
    for t, notes in ((14.0, (60, 61, 66)), (34.5, (59, 60, 65)), (55.0, (60, 63.5, 66))):       # a choir breathing in
        for k, m in enumerate(notes):
            z = held(["S0gPBwEQmJm7Ytfr2NO5", "JhACZfUpAizr7NA2gNsU", "FGseo05K4Ot4borTuZbM"][k], m, int(5.0 * SR), k + 40, near=60 if k != 1 else 67); q = np.linspace(0, 1, z.shape[1]); z = fade(eq(z, highs=2400) * q ** 2.2, .01, .07); z = level(z, -20); add(y, pan(z, (k - 1) * .6), t, -12); add(far, z, t, -7)
        b = gen("nK2lLXiySJ0g9gDbNR8o"); b = level(eq(varispeed(trim(b), -11), lows=400, highs=3500), -20); add(far, b, t + 5.0 - secs(b), -9)
    sub = np.concatenate([gen("xYoioAyF8HPEh0ozpfnv")] * 3, 1); sub = turn(loop(sub[:, 9 * SR:9 * SR + n + 2 * SR], 2.0), lambda v: eq(v, lows=38, highs=95)); y += level(sub, -20) * db(0) * swell(n, 4, 3)
    glass = np.zeros((2, n)); layer(glass, GLASS[2], 73, 0, 7, 3, 7, lows=350, highs=900, near=60, cents=22, w=1.5); layer(glass, GLASS[3], 66, 0, 8, 4, 8, lows=250, highs=700, near=60, cents=28, w=1.5); far += level(glass, -20) * db(-8)
    y = even(y + hall(far, 5.0, 1.0, lo=120, hi=5000), .45, 2500)
    c = .22 * np.sin(2 * np.pi * 3 * np.arange(n) / n) + .13 * np.sin(2 * np.pi * 17 * np.arange(n) / n + 1); t = np.cumsum(2 ** (c / 12)); t = t * n / t[-1]; w = np.pad(y, ((0, 0), (4, 4)), mode="wrap"); y = np.stack([np.interp((t - t[0]) % n + 4, np.arange(n + 8), v) for v in w])
    L.put("static", 0, top(turn(y, lambda z: eq(z, lows=32))), ids=BOX + ["OgMl948lag8vqLAyag9t", "uuj37L7kX2au0egmuVeO", "Fo8kNe8xbI0JD7Xqffde", "S0gPBwEQmJm7Ytfr2NO5", "JhACZfUpAizr7NA2gNsU", "FGseo05K4Ot4borTuZbM", "nK2lLXiySJ0g9gDbNR8o", "xYoioAyF8HPEh0ozpfnv"] + GLASS[2:], why="a music box backwards at half speed, iron groaning, a choir breathing in, sub-bass", loop=True, quality=5)
if not ONLY: L.done()
