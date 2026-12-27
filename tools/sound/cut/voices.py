"""voices.py: the VOICES lane of ASTROBONK. Cuts every spoken line, Milo's noises and Dot's humming from gen/ to out/.
Run with venv/bin/python. The words live in assets/sound/script.json; CUTS says which stretch of which recording is each line."""
import json, os, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
from kit import *
# ---- the performers' rooms ----------------------------------------------------------------------
def clean(g, a, b):
    """one line out of a take: mono, no rumble, nothing before the first breath"""
    return fade(trim(mono(eq(cut(gen(g), a, b), lows=60)), -44, pre=.012, post=.07), .008, .05)
def pauses(x, most=.75, sure=-40):
    """no silence inside the line longer than `most`"""
    m = x.mean(0); n = int(.01 * SR); e = np.array([np.sqrt((m[k:k + n] ** 2).mean()) for k in range(0, len(m) - n, n)]); h = e < np.percentile(np.abs(m), 99) * db(sure); k = 0; cuts = []
    while k < len(h):
        if h[k]:
            j = k
            while j < len(h) and h[j]: j += 1
            if (j - k) * .01 > most and k and j < len(h): cuts.append((int((k * .01 + most / 2) * SR), int((j * .01 - most / 2) * SR)))
            k = j
        else: k += 1
    y = x; f = int(.01 * SR)
    for s, t in reversed(cuts):
        a, b = y[:, :s].copy(), y[:, t:].copy(); u = np.linspace(0, 1, f); b[:, :f] = b[:, :f] * u + a[:, -f:] * (1 - u); y = np.concatenate([a[:, :-f], b], 1)
    return y
def follow(x, up=.008, down=.12):
    """the level of the voice, moment by moment"""
    k = 32; p = np.abs(x).max(0); p = p[:len(p) // k * k].reshape(-1, k).max(1); e = np.zeros(len(p)); v = 0.0; a, b = np.exp(-k / SR / up), np.exp(-k / SR / down)
    for i, q in enumerate(p): c = a if q > v else b; v = c * v + (1 - c) * q; e[i] = v
    return np.interp(np.arange(x.shape[1]), np.arange(len(e)) * k, e)
def squash(x, ratio=2.5, under=-20):
    """a gentle compressor: soft words come up to the loud ones"""
    x = x / max(peak(x), 1e-9); e = 20 * np.log10(follow(x) + 1e-6); g = np.where(e > under, (under - e) * (1 - 1 / ratio), 0); return x * db(g)
def finish(x, tail=.03, slow=False):
    e = np.nonzero(env(x, 10) > env(x, 10).max() * db(-60))[0]; x = x[:, :e[-1] + int(.03 * SR)]                     # no dead air behind the words
    y = fade(x if slow else cut(x, max(0, onset(x, -30) - .006)), .004, tail); return y * (.89 / max(peak(y), 1e-9))
def warp(x, rate):
    """tape speed that changes: rate(seconds) is an array of speeds, 1 = as recorded"""
    from scipy.interpolate import CubicSpline
    n = int(x.shape[1] * 3); t = np.arange(n) / SR; pos = np.cumsum(rate(t)); pos = pos[pos < x.shape[1] - 2]; i = np.arange(x.shape[1]); return np.stack([CubicSpline(i, c)(pos) for c in x])
def room(x, size=.25, wet=-14, dark=3500, seed=3, first=((.0071, .5), (.0133, .38), (.0214, .3))):
    r = np.random.default_rng(seed); n = int(size * SR); t = np.arange(n) / SR; out = []
    for c in x:
        h = r.normal(0, 1, n) * np.exp(-6.9 * t / size) * .05; h[:int(.008 * SR)] = 0
        for s, a in first: h[int(s * SR)] += a
        out.append(signal.fftconvolve(c, h))
    w = eq(np.stack(out), lows=150, highs=dark); y = np.concatenate([x, np.zeros((2, n - 1))], 1); return y + w * (np.sqrt((x ** 2).mean()) / np.sqrt((w ** 2).mean())) * db(wet)
def line_radio(x): return radio(squash(x), dirt=8, hiss=-50)
def dot(x): return finish(line_radio(np.concatenate([x, np.zeros((2, int(.11 * SR)))], 1)), .1)     # the line stays open a moment after the last word
def kitchen(x):
    y = room(squash(x, 2), .32, -9, 2600); y = eq(y, lows=170, highs=3600, bell=[(420, 2, .8), (2400, -3, 1)]); y = drive(level(y), 2.5)
    n = np.random.default_rng(5).normal(0, 1, y.shape[1]); n = eq(np.stack([n, n]), lows=300, highs=3000); return finish(level(y) + level(n, -76), .08)
def static(x, wrong=1.0, seed=7):
    """her, down the line; then not her. `wrong` 0..1.5"""
    r = np.random.default_rng(seed); T = secs(x); k = np.linspace(0, T * 3, 40); w = np.interp(np.arange(int(T * 3 * SR)) / SR, k, np.convolve(r.normal(0, 1, 44), np.ones(5) / 5, "valid"))
    def rate(t):
        on = np.clip((t - .35 * T) / (.45 * T), 0, 1); drift = .035 * wrong * w[:len(t)] * (.35 + .65 * on); sag = np.clip((t - (T - .42)) / .42, 0, 1) ** 2 * .3 * wrong; return 1 + drift - .02 * wrong * on - sag
    a = warp(squash(x), rate); a = np.concatenate([a, np.zeros((2, int(.25 * SR)))], 1)
    b = varispeed(squash(x), -2.2); b = np.concatenate([np.zeros((2, int(.055 * SR))), b], 1); n = min(a.shape[1], b.shape[1]); ramp = np.clip((np.arange(n) / SR - .25 * T) / (.5 * T), 0, 1) * .75 + .25
    a = level(a); b = level(b, -20 - 13 + 3 * wrong); y = a.copy(); y[:, :n] += b[:, :n] * ramp
    head = cut(y, 0, min(.5, T)); back = room(head[:, ::-1], .7, 0, 2600, 11); back = back[:, ::-1]; back = back[:, :max(1, back.shape[1] - head.shape[1])]; back = level(fade(back, .25, .01), -20 - 13); pre = back[:, -int(.5 * SR):]
    y = np.concatenate([fade(pre, .3, .005), y], 1); z = radio(y, dirt=9, hiss=-52, seed=seed); top = np.percentile(np.abs(z), 99.7); return finish(np.tanh(z / top * .8) * top, .12, True)
def comb(x, ms, back):
    d = int(ms / 1000 * SR); a = np.zeros(d + 1); a[0] = 1; a[d] = -back; return signal.lfilter([1], a, np.concatenate([x, np.zeros((2, int(.25 * SR)))], 1))
def judge(x, down=-3.0, hall=.5):
    y = pitch(squash(x, 3), down, formant=False); y = eq(y, lows=55, bell=[(110, 4, .8)]); n = y.shape[1]
    m = level(comb(eq(y, lows=250, highs=5200), 6.3, .72)) + level(comb(eq(y, lows=250, highs=5200), 9.7, .66)); t = np.arange(n) / SR; ring = eq(y, lows=300, highs=5000) * np.sin(2 * np.pi * 47 * t)
    z = np.zeros((2, m.shape[1])); z[:, :n] = level(y); z += level(m, -20 - 9); z[:, :n] += level(ring, -20 - 13); z = room(drive(level(z), 4), hall, -15, 3800, 9); return finish(eq(z, bell=[(2600, 2, .8)]), .15)
def wind_down(x, to=.5):
    T = secs(x); return warp(x, lambda t: 1 - (1 - to) * np.clip(t / (T * 1.35), 0, 1) ** 1.3)
def crush(x, rate=11025, bits=8):
    k = SR / rate; y = eq(x, highs=rate * .45); i = (np.floor(np.arange(y.shape[1]) / k) * k).astype(int); y = y[:, i]; q = 2 ** (bits - 1); return np.round(y / peak(y) * q) / q
def stutter(x, at, long=.055, times=3):
    """the chip sticks: `times` copies of `long` seconds from `at`"""
    s, n = int(at * SR), int(long * SR); f = int(.004 * SR); bit = x[:, s:s + n].copy(); bit[:, :f] *= np.linspace(0, 1, f); bit[:, -f:] *= np.linspace(1, 0, f); return np.concatenate([x[:, :s]] + [bit] * times + [x[:, s:]], 1)
def rover(x):
    y = eq(squash(x, 3), lows=420, highs=4600, bell=[(1500, 5, 1.2), (800, 2, 2)]); y = crush(y, 11025, 7); y = drive(level(y), 5); n = y.shape[1]; t = np.arange(n) / SR
    y = level(y) + level(y * np.sin(2 * np.pi * 73 * t), -20 - 15); return finish(eq(y, lows=380, highs=5200), .03)
def shady(x): return finish(eq(squash(x, 2.2), lows=85, bell=[(180, 1.5, .8), (3800, -2, 1)]), .04)
def helmet(x):
    y = eq(squash(x, 3), lows=170, highs=5200, bell=[(850, 4, 1.2), (3300, -3, 1)]); y = room(y, .07, -10, 3000, 4, ((.0021, .6), (.0043, .45), (.0067, .3))); return finish(trim(y, -40, post=.03), .04)
# ---- Milo ---------------------------------------------------------------------------------------
A, B = "18L4VCTwtBqhQVnHdnv2", "v7fBY6ZYgsQ5rn99rHZW"   # one man, two sittings
MILO = {  # name: (recording, from, to), ...
    "m_hup": [(A, .02, .45), (A, 2.38, 2.84), (B, 1.94, 2.27)],
    "m_oof": [(A, 4.8, 5.42), (B, 3.94, 4.6), (A, 6.98, 7.76), (B, 5.97, 6.78)],
    "m_whoa": [(A, 8.37, 9.18), (B, 7.18, 8.02), (B, 8.54, 9.97)],
    "m_laugh": [(A, 13.24, 14.4), (B, 11.5, 12.4)],
    "m_gasp": [(A, 15.0, 15.48), (B, 14.8, 15.24)],
    "m_sigh": [(A, 17.36, 18.72), (B, 16.72, 18.13)],
    "m_shiver": [(A, 21.2, 22.95), (B, 20.18, 21.9)],
    "m_yelp": [(A, 23.58, 24.3), (B, 22.32, 22.96)],
}
LONGEST = dict(m_laugh=1.5, m_sigh=1.4, m_shiver=1.6)
def milo(name, take):
    g, a, b = MILO[name][take]; x = pauses(clean(g, a, b), .16)
    most = LONGEST.get(name, .74)
    if secs(x) > most * 1.02: x = tempo(x, secs(x) / most)
    if (name, take) == ("m_laugh", 0): x = eq(x, lows=270, bell=[(1100, 3, .8)])   # he laughs from the chest; a laptop has none
    return helmet(x), g
# ---- Dot hums -------------------------------------------------------------------------------------
HUM = "ixj180BOESuaazAeX9aj"
# (from, to, note): where each note is in the raw take, and what it should have been (midi, C major, an octave down: her own register)
LINES = [(.15, 7.32, [(.15, .84, 55), (.84, 1.58, 64), (1.58, 2.31, 62), (2.31, 3.02, 60), (3.02, 3.76, 62), (3.76, 4.5, 60), (4.5, 5.24, 57), (5.24, 5.94, 55), (5.94, 7.32, 52)]),
         (8.85, 16.05, [(8.85, 9.57, 55), (9.57, 10.34, 64), (10.34, 11.08, 62), (11.08, 11.82, 60), (11.82, 12.58, 60), (12.58, 13.28, 59), (13.28, 14.02, 60), (14.02, 16.05, 62)])]
def marks(x, f0):
    """one mark for every period of the voice, on the crest of its fundamental; f0 = Hz at every sample"""
    low = signal.sosfiltfilt(signal.butter(3, [90, 240], "band", fs=SR, output="sos"), x); out = []; i = 0
    while i < len(x) - 700:
        p = SR / f0[i]
        if not out or i - out[-1] > 1.6 * p: j = i + int(np.argmax(low[i:i + int(p)]))
        else: a = out[-1] + int(.8 * p); j = a + int(np.argmax(low[a:a + max(2, int(.4 * p))]))
        out.append(j); i = j + 1
    return np.array(out)
def sing(x, f0, new):
    """the same breath and the same throat at another pitch: her own periods laid down closer together or further apart"""
    m = marks(x, f0); y = np.zeros(len(x) + 4000); t = float(m[0])
    while t < m[-1] - 1:
        i = int(t); k = int(np.clip(np.searchsorted(m, t), 1, len(m) - 2)); k = max(1, k - 1 if t - m[k - 1] < m[k] - t else k); p = int(min(SR / f0[m[k]], 700)); a, b = max(0, m[k] - p), min(len(x), m[k] + p)
        w = np.hanning(2 * p + 1)[p - (m[k] - a): p + (b - m[k])]; s = i - (m[k] - a)
        if s >= 0: y[s:s + b - a] += x[a:b] * w
        t += SR / new[i]
    return y[:len(x)]
def hum(which):
    """her humming, note by note put right: the scoops into the notes, the breath and the voice stay hers"""
    import librosa
    a, b, notes = LINES[which]; x = eq(cut(gen(HUM), a, b), lows=70).mean(0); p, *_ = librosa.pyin(x, fmin=100, fmax=480, sr=SR, frame_length=2048, hop_length=256)
    m = librosa.hz_to_midi(p); T = np.arange(len(m)) * 256 / SR; new = m.copy(); r = np.random.default_rng(12 + which)
    for s, e, n in notes:
        i = np.nonzero((T >= s - a) & (T < e - a))[0]; v = i[~np.isnan(m[i])]; mid = np.median(m[v[int(len(v) * .25):int(len(v) * .85)]]); d = np.clip(m[v] - mid, -1.6, .7); u = T[v] - T[v[0]]
        late = np.clip((u - .35) / .4, 0, 1); new[v] = n + d + late * .13 * np.sin(2 * np.pi * 4.9 * u + r.uniform(0, 6))
    ok = ~np.isnan(new); g = np.arange(len(x)) / SR; k = np.hanning(1323); src, dst = np.interp(g, T[ok], m[ok]), np.convolve(np.pad(np.interp(g, T[ok], new[ok]), 661, "edge"), k / k.sum(), "valid")[:len(x)]
    hz = lambda q: 440 * 2 ** ((q - 69) / 12); y = sing(x, hz(src), hz(dst)); return fade(trim(np.stack([y, y]), -48, pre=.02, post=.1), .03, .15)
CUTS = {  # line: (who, take, take, ...), a take = (recording, from, to)
"first_1": ("dot", ("mogWtQfSmdd4R7FmwvnD", 0, 4.84), ("TlTCYVRMgfw2ouUpikXH", 0, 5.01)),
"first_2": ("dot", ("mogWtQfSmdd4R7FmwvnD", 6.19, 12.35), ("TlTCYVRMgfw2ouUpikXH", 6.35, 12.65)),
"first_3": ("dot", ("mogWtQfSmdd4R7FmwvnD", 13.78, 19.18), ("TlTCYVRMgfw2ouUpikXH", 14, 19.51)),
"first_4": ("dot", ("mogWtQfSmdd4R7FmwvnD", 20.44, 27.98), ("TlTCYVRMgfw2ouUpikXH", 20.66, 28.43)),
"first_5": ("dot", ("Pw97N6TA3raN2E1hr1Nb", 16.07, 20.77), ("ztJOoW8Qf0kYADpBE2P7", 15.69, 20.58)),
"first_6": ("dot", ("mogWtQfSmdd4R7FmwvnD", 29.33, 35.6), ("TlTCYVRMgfw2ouUpikXH", 29.51, 36)),
"start_moon_1": ("dot", ("8yF117Airsuk40K09Ii4", 0, 5.35), ("9493JBTM2rgnqBVmQZoW", 0, 5.22)),
"start_moon_2": ("dot", ("8yF117Airsuk40K09Ii4", 6.26, 9.58), ("9493JBTM2rgnqBVmQZoW", 5.91, 9.22)),
"start_moon_3": ("dot", ("8yF117Airsuk40K09Ii4", 10.54, 14.36), ("9493JBTM2rgnqBVmQZoW", 9.89, 13.64)),
"start_moon_4": ("dot", ("8yF117Airsuk40K09Ii4", 15.32, 18.84), ("9493JBTM2rgnqBVmQZoW", 14.51, 18.07)),
"start_moon_5": ("dot", ("8yF117Airsuk40K09Ii4", 19.76, 23.68), ("9493JBTM2rgnqBVmQZoW", 18.88, 22.8)),
"start_mars_1": ("dot", ("Im3w7ctkbyiEIby3nHyG", 0, 5.59), ("Z8Zgaa88ZH0iqC0XU4qf", 0, 5.68)),
"start_mars_2": ("dot", ("Im3w7ctkbyiEIby3nHyG", 6.72, 9.53), ("Z8Zgaa88ZH0iqC0XU4qf", 6.76, 9.6)),
"start_mars_3": ("dot", ("Im3w7ctkbyiEIby3nHyG", 10.53, 12.93), ("Z8Zgaa88ZH0iqC0XU4qf", 10.81, 13.33)),
"start_dark_1": ("dot", ("Pw97N6TA3raN2E1hr1Nb", 0, 5.03), ("ztJOoW8Qf0kYADpBE2P7", 0, 4.94), ("DGC9Ut6algGOC4vMT1HZ", 0.1, 6.2), ("DGC9Ut6algGOC4vMT1HZ", 12.6, 18.2)),
"start_dark_2": ("dot", ("Pw97N6TA3raN2E1hr1Nb", 5.97, 9), ("ztJOoW8Qf0kYADpBE2P7", 5.81, 8.94)),
"start_dark_3": ("dot", ("Pw97N6TA3raN2E1hr1Nb", 9.93, 15.16), ("ztJOoW8Qf0kYADpBE2P7", 9.78, 14.87)),
"turtle_01": ("dot", ("APgqkhKFNxQzSpnis5t0", 0, 6.34), ("DCsQw6MeAsieqQ9lX0F4", 0, 5.74)),
"turtle_02": ("dot", ("APgqkhKFNxQzSpnis5t0", 7.46, 13.67), ("DCsQw6MeAsieqQ9lX0F4", 7.01, 13.45)),
"turtle_03": ("dot", ("I9eU3LoSMOpf58po2kfs", 0, 7.51), ("GvRbEIagHHFmARzdHrqk", 0, 6.38)),
"turtle_04": ("dot", ("APgqkhKFNxQzSpnis5t0", 14.64, 18.96), ("DCsQw6MeAsieqQ9lX0F4", 14.45, 18.74)),
"turtle_05": ("dot", ("APgqkhKFNxQzSpnis5t0", 20.02, 27.14), ("DCsQw6MeAsieqQ9lX0F4", 19.7, 26.71)),
"turtle_06": ("dot", ("I9eU3LoSMOpf58po2kfs", 7.89, 14.26), ("GvRbEIagHHFmARzdHrqk", 7.06, 13.44)),
"turtle_07": ("dot", ("I9eU3LoSMOpf58po2kfs", 15.46, 22.03), ("GvRbEIagHHFmARzdHrqk", 13.93, 20.23)),
"turtle_08": ("dot", ("APgqkhKFNxQzSpnis5t0", 28.11, 33.76), ("DCsQw6MeAsieqQ9lX0F4", 27.68, 33.44)),
"turtle_09": ("dot", ("I9eU3LoSMOpf58po2kfs", 23.09, 28.78), ("GvRbEIagHHFmARzdHrqk", 20.64, 26.18)),
"turtle_10": ("dot", ("I9eU3LoSMOpf58po2kfs", 29.78, 34.64), ("GvRbEIagHHFmARzdHrqk", 26.5, 31.76)),
"orbit_1": ("dot", ("xOrpZj5tj7s0OYlFnn1W", 0, 3.31), ("kCCYM2vI3AqlyaErtAST", 0, 3.06)),
"orbit_2": ("dot", ("xOrpZj5tj7s0OYlFnn1W", 4.66, 6.56), ("kCCYM2vI3AqlyaErtAST", 4.5, 6.36)),
"orbit_3": ("dot", ("xOrpZj5tj7s0OYlFnn1W", 7.7, 10.31), ("kCCYM2vI3AqlyaErtAST", 7.59, 10.35)),
"ring_1": ("dot", ("xOrpZj5tj7s0OYlFnn1W", 11.41, 16.7), ("kCCYM2vI3AqlyaErtAST", 11.44, 16.44)),
"ring_2": ("dot", ("xOrpZj5tj7s0OYlFnn1W", 17.89, 21.12), ("kCCYM2vI3AqlyaErtAST", 17.46, 20.6)),
"evolve_1": ("dot", ("xOrpZj5tj7s0OYlFnn1W", 22.25, 25.33), ("kCCYM2vI3AqlyaErtAST", 21.52, 24.61)),
"evolve_2": ("dot", ("xOrpZj5tj7s0OYlFnn1W", 26.5, 29.94), ("kCCYM2vI3AqlyaErtAST", 25.41, 28.58)),
"evolve_3": ("dot", ("xOrpZj5tj7s0OYlFnn1W", 31.25, 35.6), ("kCCYM2vI3AqlyaErtAST", 29.67, 33.84)),
"chest_1": ("dot", ("Im3w7ctkbyiEIby3nHyG", 19.72, 23.1), ("Z8Zgaa88ZH0iqC0XU4qf", 20.16, 23.45)),
"chest_2": ("dot", ("Im3w7ctkbyiEIby3nHyG", 23.86, 28.8), ("Z8Zgaa88ZH0iqC0XU4qf", 24.4, 29.6)),
"mini_1": ("dot", ("I68H3FoU2wkXREkQY6E7", 0, 3.25), ("wKJXiqmkbkLmhApufyzo", 0, 3.21)),
"mini_2": ("dot", ("I68H3FoU2wkXREkQY6E7", 4, 5.36), ("wKJXiqmkbkLmhApufyzo", 3.97, 5.41)),
"rover_1": ("dot", ("Im3w7ctkbyiEIby3nHyG", 14.15, 18.63), ("Z8Zgaa88ZH0iqC0XU4qf", 14.42, 18.97)),
"boss_worm_1": ("dot", ("I68H3FoU2wkXREkQY6E7", 6.68, 9.74), ("wKJXiqmkbkLmhApufyzo", 6.38, 9.48)),
"boss_worm_2": ("dot", ("I68H3FoU2wkXREkQY6E7", 10.7, 15.04), ("wKJXiqmkbkLmhApufyzo", 10.42, 14.85)),
"boss_judge_1": ("dot", ("I68H3FoU2wkXREkQY6E7", 16.14, 20.73), ("wKJXiqmkbkLmhApufyzo", 15.8, 20.25)),
"boss_judge_2": ("dot", ("I68H3FoU2wkXREkQY6E7", 21.7, 23.68), ("wKJXiqmkbkLmhApufyzo", 21.24, 23.28)),
"down_1": ("dot", ("I68H3FoU2wkXREkQY6E7", 24.71, 30.08), ("wKJXiqmkbkLmhApufyzo", 24.21, 28.88)),
"down_2": ("dot", ("GedUun5sti6ly9Rfxwqe", 0, 3.19), ("Y5mVHCNNIAeTqixLwMZw", 0, 3.32)),
"down_judge": ("dot", ("GedUun5sti6ly9Rfxwqe", 4.31, 8.73), ("Y5mVHCNNIAeTqixLwMZw", 4.79, 9.28)),
"door_1": ("dot", ("GedUun5sti6ly9Rfxwqe", 9.69, 13.12), ("Y5mVHCNNIAeTqixLwMZw", 10.22, 13.64)),
"door_2": ("dot", ("GedUun5sti6ly9Rfxwqe", 13.92, 16.88), ("Y5mVHCNNIAeTqixLwMZw", 14.45, 17.4)),
"night_1": ("dot", ("Pw97N6TA3raN2E1hr1Nb", 21.78, 26.36), ("ztJOoW8Qf0kYADpBE2P7", 21.1, 25.5)),
"night_2": ("dot", ("Pw97N6TA3raN2E1hr1Nb", 27.23, 30), ("ztJOoW8Qf0kYADpBE2P7", 26.27, 29.12)),
"low_1": ("dot", ("pFlmTmLMLl4H6s91rEhf", 0, 4.5), ("7i1iR9BtvuWAvk9S7qFT", 0, 4.68)),
"low_2": ("dot", ("pFlmTmLMLl4H6s91rEhf", 5.57, 8.67), ("7i1iR9BtvuWAvk9S7qFT", 5.68, 9.28)),
"low_3": ("dot", ("pFlmTmLMLl4H6s91rEhf", 9.44, 12.17), ("7i1iR9BtvuWAvk9S7qFT", 9.59, 12.32)),
"low_4": ("dot", ("pFlmTmLMLl4H6s91rEhf", 12.88, 15.69), ("7i1iR9BtvuWAvk9S7qFT", 12.87, 15.65)),
"clock_1": ("dot", ("pFlmTmLMLl4H6s91rEhf", 16.44, 20.01), ("7i1iR9BtvuWAvk9S7qFT", 16.14, 19.97)),
"static_before": ("dot", ("cOVW2Y0WGYF22HkzFs01", 0, 6.28), ("X4crKy6r8p4vC5K6Gk66", 0, 6.21)),
"static_1": ("static", ("rttZRxOCGGgj7GxvN4aD", 0, 2.5), ("YcwFQNh1YqvGSIWi0UhM", 0, 2.54)),
"static_2": ("static", ("rttZRxOCGGgj7GxvN4aD", 3.14, 6.52), ("YcwFQNh1YqvGSIWi0UhM", 3.22, 6.49)),
"static_3": ("static", ("rttZRxOCGGgj7GxvN4aD", 7.33, 9.93), ("YcwFQNh1YqvGSIWi0UhM", 7.4, 10.18)),
"static_4": ("static", ("rttZRxOCGGgj7GxvN4aD", 10.97, 13.04), ("YcwFQNh1YqvGSIWi0UhM", 11.13, 13.26)),
"static_5": ("static", ("rttZRxOCGGgj7GxvN4aD", 13.96, 16.86), ("YcwFQNh1YqvGSIWi0UhM", 14.16, 17.04)),
"static_6": ("static", ("rttZRxOCGGgj7GxvN4aD", 17.75, 20.96), ("YcwFQNh1YqvGSIWi0UhM", 18.01, 21.36)),
"static_over": ("dot", ("cOVW2Y0WGYF22HkzFs01", 7.47, 14.17), ("X4crKy6r8p4vC5K6Gk66", 7.27, 13.78)),
"death_1": ("dot", ("cOVW2Y0WGYF22HkzFs01", 15.24, 19.13), ("X4crKy6r8p4vC5K6Gk66", 14.74, 18.16)),
"death_2": ("dot", ("cOVW2Y0WGYF22HkzFs01", 19.92, 24.38), ("X4crKy6r8p4vC5K6Gk66", 19.11, 23.5)),
"death_3": ("dot", ("cOVW2Y0WGYF22HkzFs01", 25.05, 28.32), ("X4crKy6r8p4vC5K6Gk66", 24.1, 27.12)),
"rewind_1": ("dot", ("GedUun5sti6ly9Rfxwqe", 17.68, 19.91), ("Y5mVHCNNIAeTqixLwMZw", 18.38, 20.52)),
"rewind_2": ("dot", ("GedUun5sti6ly9Rfxwqe", 20.64, 24.95), ("Y5mVHCNNIAeTqixLwMZw", 21.26, 25.64)),
"best_1": ("dot", ("GedUun5sti6ly9Rfxwqe", 25.61, 28.88), ("Y5mVHCNNIAeTqixLwMZw", 26.41, 30.08)),
"short_1": ("dot", ("QdZjfs6M5DIsklbkR6bd", 0, 2.12), ("Mw8WnCDHM41YNyZtQaSX", 0, 2.15)),
"short_2": ("dot", ("QdZjfs6M5DIsklbkR6bd", 3.55, 7.91), ("Mw8WnCDHM41YNyZtQaSX", 3.49, 7.5)),
"long_1": ("dot", ("QdZjfs6M5DIsklbkR6bd", 8.9, 12.16), ("Mw8WnCDHM41YNyZtQaSX", 8.42, 11.48)),
"long_2": ("dot", ("QdZjfs6M5DIsklbkR6bd", 13.21, 18.4), ("Mw8WnCDHM41YNyZtQaSX", 12.34, 17.36)),
"won_1": ("dot", ("QdZjfs6M5DIsklbkR6bd", 19.39, 24.76), ("Mw8WnCDHM41YNyZtQaSX", 18.24, 23.4)),
"won_2": ("dot", ("QdZjfs6M5DIsklbkR6bd", 25.67, 28.88), ("Mw8WnCDHM41YNyZtQaSX", 24.18, 27.44)),
"idle_1": ("dot", ("MyIUiqsHiAVcYzMmJrDM", 0, 4.05), ("QGoyKzDrEWLFzgLXQIYw", 0, 4.18)),
"idle_2": ("dot", ("MyIUiqsHiAVcYzMmJrDM", 4.95, 11.16), ("QGoyKzDrEWLFzgLXQIYw", 4.47, 11.32)),
"fly_1": ("dot", ("pFlmTmLMLl4H6s91rEhf", 20.74, 24.3), ("7i1iR9BtvuWAvk9S7qFT", 20.6, 24.16)),
"fly_2": ("dot", ("pFlmTmLMLl4H6s91rEhf", 24.88, 28.72), ("7i1iR9BtvuWAvk9S7qFT", 24.64, 28.32)),
"comet_1": ("dot", ("MyIUiqsHiAVcYzMmJrDM", 12.18, 15.2), ("QGoyKzDrEWLFzgLXQIYw", 12.42, 15.58)),
"whoopee_1": ("dot", ("MyIUiqsHiAVcYzMmJrDM", 16.15, 18.69), ("QGoyKzDrEWLFzgLXQIYw", 16.66, 19.5)),
"ragu_1": ("dot", ("MyIUiqsHiAVcYzMmJrDM", 19.46, 21.48), ("QGoyKzDrEWLFzgLXQIYw", 20.36, 22.78)),
"mimic_1": ("dot", ("MyIUiqsHiAVcYzMmJrDM", 22.41, 24.77), ("QGoyKzDrEWLFzgLXQIYw", 23.71, 26.01)),
"cage_1": ("dot", ("MyIUiqsHiAVcYzMmJrDM", 25.62, 29.68), ("QGoyKzDrEWLFzgLXQIYw", 26.94, 31.04)),
"shop_1": ("dot", ("40B6A2ohS1zpdzRZk7ls", 0, 1.9), ("FyHVWRqfjy3CXU0VInAl", 0, 2.59), ("DGC9Ut6algGOC4vMT1HZ", 7, 9.2), ("DGC9Ut6algGOC4vMT1HZ", 18.8, 21)),
"shop_2": ("dot", ("40B6A2ohS1zpdzRZk7ls", 2.74, 4.62), ("FyHVWRqfjy3CXU0VInAl", 2.73, 4.63), ("DGC9Ut6algGOC4vMT1HZ", 9.7, 11.9), ("DGC9Ut6algGOC4vMT1HZ", 21.4, 23.36)),
"coop_join": ("dot", ("40B6A2ohS1zpdzRZk7ls", 5.25, 8.29), ("FyHVWRqfjy3CXU0VInAl", 5.33, 8.46)),
"coop_down": ("dot", ("40B6A2ohS1zpdzRZk7ls", 8.89, 12.21), ("FyHVWRqfjy3CXU0VInAl", 9.05, 12.42)),
"coop_up": ("dot", ("40B6A2ohS1zpdzRZk7ls", 12.97, 15.16), ("FyHVWRqfjy3CXU0VInAl", 13.03, 15.14)),
"hum_sorry": ("dot", ("40B6A2ohS1zpdzRZk7ls", 15.73, 18.44), ("FyHVWRqfjy3CXU0VInAl", 15.87, 18.26)),
"boot_1": ("dot", ("40B6A2ohS1zpdzRZk7ls", 18.98, 21.28), ("FyHVWRqfjy3CXU0VInAl", 18.98, 21.2)),
"kitchen_1": ("kitchen", ("ZWJdiDWurHBWBvt1gGMs", 0, 4.89), ("bls3zPo6OJbB46axqke5", 0, 5.04)),
"kitchen_2": ("kitchen", ("ZWJdiDWurHBWBvt1gGMs", 6.09, 9.51), ("bls3zPo6OJbB46axqke5", 6.25, 9.6)),
"kitchen_3": ("kitchen", ("ZWJdiDWurHBWBvt1gGMs", 10.63, 14.61), ("bls3zPo6OJbB46axqke5", 10.63, 14.49)),
"kitchen_4": ("kitchen", ("ZWJdiDWurHBWBvt1gGMs", 15.73, 20.08), ("bls3zPo6OJbB46axqke5", 15.59, 20.08)),
"judge_arrive_1": ("judge", ("JV8K9uakurLRUO1bfmD4", 0, 1.45), ("M1ZW3eRU0wKwwnp5Rvkn", 0, 1.5)),
"judge_arrive_2": ("judge", ("JV8K9uakurLRUO1bfmD4", 2.47, 6.32), ("M1ZW3eRU0wKwwnp5Rvkn", 2.71, 7.12)),
"judge_order": ("judge", ("4UZ4T5bOVfNax6nGGwFV", 0, 0.83), ("HjlZg3zu8p6bYHzde1Ne", 0, 0.82)),
"judge_guilty": ("judge", ("4UZ4T5bOVfNax6nGGwFV", 1.64, 3.54), ("HjlZg3zu8p6bYHzde1Ne", 2.08, 4.3)),
"judge_overruled": ("judge", ("4UZ4T5bOVfNax6nGGwFV", 4.08, 5.18), ("HjlZg3zu8p6bYHzde1Ne", 5.43, 6.54)),
"judge_sustained": ("judge", ("4UZ4T5bOVfNax6nGGwFV", 5.74, 6.82), ("HjlZg3zu8p6bYHzde1Ne", 7.58, 8.7)),
"judge_contempt": ("judge", ("4UZ4T5bOVfNax6nGGwFV", 7.3, 8.59), ("HjlZg3zu8p6bYHzde1Ne", 9.75, 11.09)),
"judge_objection": ("judge", ("4UZ4T5bOVfNax6nGGwFV", 9.12, 10.1), ("HjlZg3zu8p6bYHzde1Ne", 12.17, 13.25)),
"judge_down": ("judge", ("4UZ4T5bOVfNax6nGGwFV", 10.92, 13.77), ("HjlZg3zu8p6bYHzde1Ne", 14.54, 17.56)),
"judge_wins": ("judge", ("4UZ4T5bOVfNax6nGGwFV", 14.69, 16.4), ("HjlZg3zu8p6bYHzde1Ne", 18.79, 20.4)),
"rover_arrive_1": ("rover", ("vzIoupTl8y5N3Gvy5lLo", 0, 2.58), ("RcIZOIBhoKNxolpjU9a5", 0, 2.73)),
"rover_arrive_2": ("rover", ("tjIHSOXNbRzYkC8IBoCs", 0, 2.83), ("jUi6PuVxC7lfKgTn46I4", 0, 2.9)),
"rover_sample": ("rover", ("tjIHSOXNbRzYkC8IBoCs", 4.07, 5.58), ("jUi6PuVxC7lfKgTn46I4", 4.13, 5.67)),
"rover_still": ("rover", ("tjIHSOXNbRzYkC8IBoCs", 6.55, 8.52), ("jUi6PuVxC7lfKgTn46I4", 6.92, 8.95)),
"rover_rock": ("rover", ("vzIoupTl8y5N3Gvy5lLo", 4.12, 7.76), ("RcIZOIBhoKNxolpjU9a5", 4.03, 7.68)),
"rover_down": ("rover", ("tjIHSOXNbRzYkC8IBoCs", 9.5, 12.64), ("jUi6PuVxC7lfKgTn46I4", 10.15, 13.36)),
"shady_hello_1": ("shady", ("V4ZOFGw5DdBmzzD1AkG8", 0, 2.54), ("8rhbmG8Rh650hHkYhVEU", 0, 1.97)),
"shady_hello_2": ("shady", ("s8hBdDT1dCky3k6rgWvL", 0, 4.15), ("sGmmE4YtlYTdOJd8z89x", 0, 4.2)),
"shady_hello_3": ("shady", ("s8hBdDT1dCky3k6rgWvL", 4.96, 7.14), ("sGmmE4YtlYTdOJd8z89x", 5.12, 7.35)),
"shady_buy_1": ("shady", ("s8hBdDT1dCky3k6rgWvL", 7.88, 9.64), ("sGmmE4YtlYTdOJd8z89x", 8.24, 10.02)),
"shady_buy_2": ("shady", ("V4ZOFGw5DdBmzzD1AkG8", 3.32, 6.32), ("8rhbmG8Rh650hHkYhVEU", 2.99, 5.92)),
"shady_buy_3": ("shady", ("s8hBdDT1dCky3k6rgWvL", 10.26, 12), ("sGmmE4YtlYTdOJd8z89x", 10.71, 12.48)),
"shady_broke": ("shady", ("s8hBdDT1dCky3k6rgWvL", 12.72, 14.34), ("sGmmE4YtlYTdOJd8z89x", 13.19, 14.66)),
"shady_bye": ("shady", ("s8hBdDT1dCky3k6rgWvL", 14.78, 18.8), ("sGmmE4YtlYTdOJd8z89x", 15.34, 19.36)),
}
SECOND = """first_3 first_4 first_5 first_6 start_moon_2 start_moon_5 start_mars_1 start_mars_2 start_mars_3 start_dark_2 turtle_01 turtle_02
turtle_04 turtle_05 orbit_1 orbit_2 evolve_2 chest_2 mini_1 boss_worm_2 boss_judge_1 down_1 down_2 door_1 door_2 night_1
static_before static_over death_1 death_2 rewind_1 rewind_2 short_2 long_2 idle_1 idle_2 fly_1 comet_1 mimic_1 cage_1 coop_up hum_sorry boot_1
kitchen_1 kitchen_3 static_5 judge_arrive_2 judge_guilty judge_sustained judge_objection judge_wins rover_still shady_hello_1 shady_buy_2""".split()   # lines whose second take is the better one
PICK = {l: 1 for l in SECOND} | dict(start_dark_1=2, shop_1=2, shop_2=2)   # taken again: the first readings were whispered
def hold(x, a, b, times):
    """the vowel between a and b seconds is held `times` as long"""
    f = int(.012 * SR); mid = tempo(cut(x, a, b), 1 / times); u = np.linspace(0, 1, f); p, q = cut(x, 0, a + .012), cut(x, b - .012); p[:, -f:] = p[:, -f:] * (1 - u) + mid[:, :f] * u; e = mid[:, f:].copy(); e[:, -f:] = e[:, -f:] * (1 - u) + q[:, :f] * u; return np.concatenate([p, e, q[:, f:]], 1)
SPECIAL = {
    "judge_sustained": lambda x: hold(x, .47, .61, 14),          # held far too long
    "judge_down": lambda x: wind_down(x, .5),                   # the tape machine dies
    "rover_down": lambda x: wind_down(x, .72),
    "rover_sample": lambda x: stutter(x, .09, .13, 2),          # the chip sticks: S-s-sample
    "rover_still": lambda x: stutter(x, 1.15, .11, 2),
}
WRONG = dict(static_1=.55, static_2=.8, static_3=.9, static_4=.9, static_5=1.0, static_6=1.2)
def finished(lid, take=None):
    """(finished, clean, recording) of a line"""
    who, *takes = CUTS[lid]; g, a, b = takes[PICK.get(lid, 0) if take is None else take]; x = pauses(clean(g, a, b)); c = finish(x)
    if lid in SPECIAL: x = SPECIAL[lid](x)
    y = {"dot": dot, "kitchen": kitchen, "judge": judge, "rover": rover, "shady": shady}[who](x) if who != "static" else static(x, WRONG[lid], 7 + len(lid) + int(lid[-1]))
    return y, c, g
# ---- deliver ----
if __name__ == "__main__":
    L = Lane("voices"); script = json.load(open(os.path.join(ROOT, "../../assets/sound/script.json"))); CLEAN = os.path.join(OUT, "clean"); os.makedirs(CLEAN, exist_ok=True)
    for l in script:
        if l.get("later"): print("still to be recorded:", l["id"], "-", l["text"]); continue
        if l["id"] not in CUTS: continue                                  # the second session's: voices2.py cuts it
        y, c, g = finished(l["id"]); save(c, os.path.join(CLEAN, l["id"] + ".wav")); L.put("v_" + l["id"], 0, y, ids=[g], why=l["how"], text=l["text"], who=l["who"], **({"slow": True} if l["who"] == "static" else {}))
    for n in MILO:
        for k in range(len(MILO[n])): y, g = milo(n, k); L.put(n, k, y, ids=[g], who="milo", why="effort inside a helmet")
    for k in 0, 1:
        h = hum(k); save(finish(h), os.path.join(CLEAN, f"hum_{k}.wav")); why = ("first", "second")[k] + " line of the lullaby, C major, 83 bpm, in 3, starts on the upbeat"
        L.put("hum", k, finish(radio(squash(h), lo=190, hi=3300, dirt=6, hiss=-50), .15, True), ids=[HUM], why=why, who="dot", key=0, bpm=83, slow=True); L.put("hum_kitchen", k, finish(kitchen(h), .15, True), ids=[HUM], why=why, who="kitchen", key=0, bpm=83, slow=True)
    L.done()
