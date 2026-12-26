#!/usr/bin/env python3
"""Does it flash? Measures films of the game the way broadcasters do (WCAG 2.3.1, ITU-R BT.1702).

  python3 tools/dev/flashes.py FILM.mp4 [...]        one line for each, the worst first
  python3 tools/dev/flashes.py --strip OUT.png FILM  and the second in question, picture by picture
  python3 tools/dev/flashes.py --fps 15 FILM         one that was filmed with --every 2
  python3 tools/dev/flashes.py --self-check

A change counts from a tenth of all the light a screen can give (or from one saturated red to
anything else), and only where more than a quarter of any third by third of the picture (ten degrees,
for somebody at a desk) goes the same way at the same moment. There and back again is one flash. More
than three of them in any second is what nobody may be shown who has not been asked: FAIL. More than
two is worth a look: LOOK.

What merely moves is not a flash: a canyon that goes past a running man changes every point of the
picture, but one here and one there, and as many up as down. Films by film.sh and reel.sh have the 30
pictures a second this needs, whatever machine drew them. One with a large --every has not: it is a
time-lapse, in which the sun going down is a flash. film.sh writes into the film how many it has, and
fewer than 15 are refused. Nor has a screen recording of a slow machine, and that one cannot say so."""
import subprocess
import sys

import numpy as np

W, H, CELL = 320, 180, 5          # the picture, and how many of its points make a patch
FPS = 30
STEP, DARK = 0.10, 0.80           # a change of this much light, if the darker of the two is below that
REDS = 20.0 / 320.0               # and of this much red
SHARE = 0.25


def linear(v):
    v = v.astype(np.float32) / 255.0
    return np.where(v <= 0.04045, v / 12.92, ((v + 0.055) / 1.055) ** 2.4)


def pace(film):
    """How many pictures it has for a second of play: what film.sh wrote into it, or else what it runs at."""
    def ask(what):
        return subprocess.run(["ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", what, "-of", "csv=p=0", film], stdout=subprocess.PIPE, check=True, text=True).stdout.strip()
    said = ask("format_tags=comment").rpartition("pictures in a second of play: ")
    if said[1]:
        return round(float(said[2].strip().strip('"')))
    a, b = ask("stream=avg_frame_rate").split("/")
    return round(int(a) / max(int(b), 1))


def pictures(film):
    cmd = ["ffmpeg", "-loglevel", "error", "-i", film, "-vf", f"scale={W}:{H}:flags=area", "-f", "rawvideo", "-pix_fmt", "rgb24", "-"]
    raw = subprocess.run(cmd, stdout=subprocess.PIPE, check=True).stdout
    return np.frombuffer(raw, np.uint8).reshape(-1, H, W, 3)


def patches(frames):
    """Light and redness of every patch in every picture."""
    n = len(frames)
    lum = np.empty((n, H // CELL, W // CELL), np.float32)
    red = np.empty_like(lum)
    pure = np.empty(lum.shape, bool)
    for i, f in enumerate(frames):
        c = linear(f).reshape(H // CELL, CELL, W // CELL, CELL, 3).mean(axis=(1, 3))
        lum[i] = c @ np.array([0.2126, 0.7152, 0.0722], np.float32)
        red[i] = np.maximum(c[..., 0] - c[..., 1] - c[..., 2], 0.0)
        pure[i] = c[..., 0] >= 0.8 * np.maximum(c.sum(axis=-1), 1e-6)
    return lum, red, pure


def turns(x, step, counts):
    """For every patch the pictures in which it has gone a full step the other way than last time.
    `counts(low, high)` may still refuse one."""
    n = len(x)
    ups, downs = np.zeros(x.shape, bool), np.zeros(x.shape, bool)
    low, high = x[0].copy(), x[0].copy()      # since it last turned
    way = np.zeros(x.shape[1:], np.int8)
    for i in range(1, n):
        low, high = np.minimum(low, x[i]), np.maximum(high, x[i])
        up = (way <= 0) & (x[i] - low >= step) & counts(i, low, x[i])
        down = (way >= 0) & (high - x[i] >= step) & counts(i, x[i], high) & ~up
        ups[i], downs[i] = up, down
        way = np.where(up, 1, np.where(down, -1, way)).astype(np.int8)
        low, high = np.where(up | down, x[i], low), np.where(up | down, x[i], high)
        # (going on the way it went is the same change, not another one)
        high = np.where(way < 0, np.minimum(high, np.maximum(x[i], low)), high)
        low = np.where(way > 0, np.maximum(low, np.minimum(x[i], high)), low)
    return ups, downs


def together(up, down):
    """How often each third by third of the picture has changed as one, picture by picture: only when
    more than a quarter of it goes the same way within a tenth of a second, and then the other way."""
    n, h, w = up.shape
    wh, ww = h // 3, w // 3

    def share(t):
        near = t.copy()
        for k in (1, 2):
            near[k:] |= t[:-k]
        s = np.pad(np.cumsum(np.cumsum(near, 1, dtype=np.int32), 2), ((0, 0), (1, 0), (1, 0)))
        return (s[:, wh:, ww:] - s[:, :-wh, ww:] - s[:, wh:, :-ww] + s[:, :-wh, :-ww]) / (wh * ww)

    u, d = share(up), share(down)
    way = np.zeros(u.shape[1:], np.int8)
    turned = np.zeros(u.shape, bool)
    for i in range(n):
        # (what goes past makes one point brighter as it makes another one darker)
        a = (u[i] - d[i] > SHARE) & (way <= 0)
        b = (d[i] - u[i] > SHARE) & (way >= 0)
        turned[i] = a | b
        way = np.where(a, 1, np.where(b, -1, way)).astype(np.int8)
    return turned


def most(turned):
    """The most changes any part of the picture has seen within one second; when, and which part."""
    n = len(turned)
    total = np.concatenate([np.zeros((1, *turned.shape[1:]), np.int32), np.cumsum(turned, axis=0, dtype=np.int32)])
    best = (0, 0, (0, 0))
    for i in range(1, n + 1):
        c = total[i] - total[max(0, i - FPS)]
        k = np.unravel_index(np.argmax(c), c.shape)
        if c[k] > best[0]:
            best = (int(c[k]), i - 1, (int(k[1]), int(k[0])))
    return best


def judge(lum, red, pure):
    # (either of the two pictures a change lies between has to be of that red)
    near = pure.copy()
    for k in range(1, 5):
        near[k:] |= pure[:-k]
    found = []
    for name, x, step, counts in (("light", lum, STEP, lambda i, lo, hi: lo < DARK), ("red", red, REDS, lambda i, lo, hi: near[i])):
        up, down = turns(x, step, counts)
        times, at, where = most(together(up, down))
        if times > 4:
            found.append(("FAIL" if times > 6 else "LOOK", name, times / 2, at, where))
    return found


def self_check():
    t = np.arange(3 * FPS) / FPS
    def film(hz, lo, hi, size, colour=(1.0, 1.0, 1.0)):
        x = np.where((t * hz) % 1.0 < 0.5, hi, lo)
        f = np.full((len(t), H, W, 3), 40, np.uint8)
        f[:, 20:20 + size, 20:20 + size] = (255 * x[:, None, None, None] * np.array(colour)).astype(np.uint8)
        return f
    cases = [
        ("a lamp at five a second", film(5, 0.2, 0.9, 80), "FAIL"),
        ("the same at two", film(2, 0.2, 0.9, 80), None),
        ("a small one", film(5, 0.2, 0.9, 20), None),
        ("a faint one", film(5, 0.50, 0.56, 80), None),
        ("a red one", film(5, 0.2, 0.6, 80, (1.0, 0.0, 0.0)), "FAIL"),
        ("in between", film(3, 0.2, 0.9, 80), "LOOK"),
    ]
    x = (np.arange(W)[None] + 7 * np.arange(len(t))[:, None]) // 20 % 2
    stripes = np.where(x, 200, 30).astype(np.uint8)[:, None, :, None].repeat(H, 1).repeat(3, 3)
    cases.append(("a fence that goes past", stripes, None))
    bad = 0
    for name, f, want in cases:
        got = judge(*patches(f))
        ok = (got[0][0] if got else None) == want
        bad += not ok
        print("ok  " if ok else "BAD ", name, got)
    return 1 if bad else 0


def strip(frames, at, where, out):
    """The second that ends there, in twelve pictures, with a frame round the part it is about."""
    x, y = where[0] * CELL, where[1] * CELL
    w, h = W // CELL // 3 * CELL, H // CELL // 3 * CELL
    pics = []
    for i in np.linspace(max(0, at - FPS + 1), at, 12).round().astype(int):
        p = frames[i].copy()
        for a, b in ((slice(y, y + h), slice(x, x + 2)), (slice(y, y + h), slice(x + w - 2, x + w)), (slice(y, y + 2), slice(x, x + w)), (slice(y + h - 2, y + h), slice(x, x + w))):
            p[a, b] = (255, 255, 0)
        pics.append(np.pad(p, ((2, 2), (2, 2), (0, 0))))
    sheet = np.concatenate([np.concatenate(pics[r * 4:r * 4 + 4], axis=1) for r in range(3)])
    subprocess.run(["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{sheet.shape[1]}x{sheet.shape[0]}", "-i", "-", out], input=sheet.tobytes(), check=True)


def main():
    global FPS
    told = 0
    args = sys.argv[1:]
    if args == ["--self-check"]:
        return self_check()
    out = None
    while args and args[0] in ("--strip", "--fps"):
        if args[0] == "--strip":
            out = args[1]
        else:
            told = int(args[1])
        args = args[2:]
    rows = []
    for film in args:
        FPS = told or pace(film)
        if FPS < 15:
            print(f"?    {film}: {FPS} pictures a second are too few to say")
            continue
        frames = pictures(film)
        found = judge(*patches(frames))
        rows.append((min([0 if f[0] == "FAIL" else 1 for f in found], default=2), film, len(frames) / FPS, FPS, found))
        if out and found:
            strip(frames, found[0][3], found[0][4], out)
    rows.sort(key=lambda r: r[0])
    for rank, film, secs, fps, found in rows:
        what = "; ".join(f"{v} {name}: {times:g} flashes in the second before {at / fps:.1f} s ({x * 100 * CELL // W} % from the left, {y * 100 * CELL // H} % from the top)" for v, name, times, at, (x, y) in found)
        print(f"{['FAIL', 'LOOK', 'ok  '][rank]} {film} ({secs:.1f} s) {what}")
    return 1 if any(r[0] == 0 for r in rows) else 0


if __name__ == "__main__":
    sys.exit(main())
