#!/usr/bin/env python3
"""Draw what `astrobonk --render-audio <dir>` recorded, for people who judge sound by eye.

  audio_sheet.py <dir>                      every sheet, into <dir>/sheets/
  audio_sheet.py <dir> --only 'sfx_Chest*'  one big sheet of just those files
  audio_sheet.py <dir> --roll music_Moon_calm.wav --from 0 --to 32 [--bar 1.935]
                                            one file as a piano roll, with bar lines

Within a sheet every panel has the same clock and the same decibels, so what looks longer IS
longer and what looks brighter IS louder. Effects are spectrograms on an octave scale; music is
a piano roll made by listening (a constant-Q transform), with the letter names on the side.
Needs numpy, scipy and matplotlib.
"""
import argparse
import fnmatch
import os
import sys

import numpy as np
from scipy import signal
from scipy.io import wavfile

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt

INK, DIM, PAPER = "#e8e6f0", "#7d7a90", "#0d0c14"
LEFT, RIGHT = "#6fc3df", "#f2a65a"
NAMES = ["C", "", "D", "", "E", "F", "", "G", "", "A", "", "B"]
plt.rcParams.update({
    "figure.facecolor": PAPER, "axes.facecolor": PAPER, "savefig.facecolor": PAPER,
    "text.color": INK, "axes.labelcolor": DIM, "axes.edgecolor": "#2a2838",
    "xtick.color": DIM, "ytick.color": DIM, "font.size": 8,
})

# what the game calls them, in the order one would want to hear them
SHORT = ["Hit", "Crit", "Kill", "Pickup", "Hurt", "Bonk", "Step", "Jump", "Land", "Bhop", "Slide", "Whoosh", "Blink", "Twinkle",
         "Click", "Coin", "Pot", "Thorns", "Tag", "Flashlight", "Discharge", "Splat", "Whoopee", "SporePop", "Slam"]
# what he hits them with, and what the shield says to that
ARMS = ["Pew", "Rivet", "Thwip", "Twang", "Drone", "Zap", "Rocket", "Boom", "Frost", "Ping", "Yoyo", "Shield", "Gavel"]
# the inside of the visor, and the man in it
VISOR = ["Hover", "Deal", "Pick", "Deny", "Tally", "Stamp", "Open", "Close", "RadioOn", "RadioOff", "Tank", "Wheee",
         "Hup", "Oof", "Whoa", "Laugh", "Gasp", "Sigh", "Shiver", "Yelp"]
LONG = ["BigKill", "BossRoar", "BossArrive", "BossDown", "StaticRise", "Chest", "ChestPop", "LevelUp", "Boon", "Evolve", "Shrine",
        "Heal", "Teleport", "Rewind", "Complete", "Death", "Comet", "Toll", "Whine", "Chomp", "Spore", "Grind"]


def load(path):
    rate, x = wavfile.read(path)
    x = x.astype(np.float64) / 32768.0
    return rate, (x if x.ndim == 2 else np.stack([x, x], 1))


def db(x):
    return 20 * np.log10(np.maximum(x, 1e-7))


def octaves(x, rate, frames=420, low=40.0, high=18000.0, rows=170):
    """Power at `rows` pitches an equal step apart, at `frames` moments."""
    hop = max(1, len(x) // frames)
    size = 2048 if rate * 0.02 < hop else 1024
    pad = np.concatenate([np.zeros(size // 2), x, np.zeros(size)])
    win = np.hanning(size)
    idx = np.arange(0, len(x), hop)[:frames]
    spec = np.abs(np.fft.rfft(np.stack([pad[i:i + size] * win for i in idx]), 8192, axis=1)) / win.sum() * 2
    hz = low * (high / low) ** (np.arange(rows) / (rows - 1))
    bins = hz * 8192 / rate
    lo = np.floor(bins).astype(int)
    frac = bins - lo
    return hz, idx / rate, db(spec[:, lo] * (1 - frac) + spec[:, lo + 1] * frac).T


def panel(top, main, path, title, secs, floor, ceil):
    rate, x = load(path)
    n = int(secs * rate)
    heard = len(x) / rate
    x = np.vstack([x[:n], np.zeros((max(0, n - len(x)), 2))])
    t = np.arange(n) / rate
    step = max(1, n // 1400)
    for ch, colour in ((0, LEFT), (1, RIGHT)):
        cut = x[: n // step * step, ch].reshape(-1, step)
        top.fill_between(t[: n // step * step : step], cut.min(1), cut.max(1), color=colour, lw=0, alpha=0.75)
    top.set_xlim(0, secs)
    top.set_ylim(-0.45, 0.45)
    top.axis("off")
    peak = db(np.abs(x).max())
    top.set_title(f"{title}", fontsize=9, loc="left", pad=2, color=INK)
    top.set_title(f"{heard:.2f} s  {peak:.0f} dB", fontsize=7, loc="right", pad=2, color=DIM)
    hz, when, p = octaves(x.mean(1), rate)
    main.pcolormesh(when, hz, p, vmin=floor, vmax=ceil, cmap="magma", shading="nearest", rasterized=True)
    main.set_yscale("log")
    main.set_ylim(40, 18000)
    main.set_yticks([100, 1000, 10000])
    main.set_yticklabels(["100", "1k", "10k"], fontsize=6)
    main.minorticks_off()
    main.set_xlim(0, secs)
    main.tick_params(axis="x", labelsize=6)


def sheet(out, title, files, secs, cols, floor=-86, ceil=-22, size=(3.0, 2.3)):
    """`files` is (caption, path) pairs."""
    if not files:
        return
    rows = (len(files) + cols - 1) // cols
    wide, high = size[0] * cols, size[1] * rows + 0.45
    fig = plt.figure(figsize=(wide, high))
    cells = fig.add_gridspec(rows, cols, left=0.35 / wide, right=1 - 0.1 / wide, top=1 - 0.65 / high, bottom=0.25 / high,
                             wspace=0.14, hspace=0.27)
    for i, (name, path) in enumerate(files):
        cell = cells[i // cols, i % cols].subgridspec(2, 1, height_ratios=[1, 3.6], hspace=0.03)
        panel(fig.add_subplot(cell[0]), fig.add_subplot(cell[1]), path, name, secs, floor, ceil)
    fig.text(0.1 / wide, 1 - 0.26 / high, title, fontsize=12, color=INK)
    fig.savefig(out, dpi=100)
    plt.close(fig)
    print(out)


def listen(x, rate, low, high, third=3):
    """How loud every note is, `third` slices to the semitone, fifty times a second."""
    secs = int(np.ceil(len(x) / rate + 0.6))
    whole = np.fft.rfft(x.mean(1), secs * rate)  # bins are 1/secs hertz apart
    notes = np.arange(low - 0.5, high + 0.5, 1 / third)
    keep = int(len(x) / rate * 50)
    rows = []
    for note in notes:
        hz = 440 * 2 ** ((note - 69) / 12)
        wide = max(hz * (2 ** (1 / 24) - 2 ** (-1 / 24)) * 0.62, 3.0)
        # only the bins this note can be heard in, moved down to nothing: a small transform each
        per = int(np.ceil(wide * 8 / 50))
        size = per * 50 * secs
        lo = int(hz * secs) - size // 2
        idx = np.arange(lo, lo + size)
        band = np.where((idx >= 0) & (idx < len(whole)), whole[np.clip(idx, 0, len(whole) - 1)], 0)
        env = np.abs(np.fft.ifft(band * np.exp(-0.5 * ((idx / secs - hz) / wide) ** 2))) * 2 * size / (secs * rate)
        rows.append(np.sqrt((env[: keep * per].reshape(-1, per) ** 2).mean(1)))
    return notes, np.arange(keep) / 50, db(np.array(rows))


def piano(ax, path, low, high, t0=0.0, t1=None, floor=52, bar=0.0):
    rate, x = load(path)
    x = x[int(t0 * rate): int(t1 * rate) if t1 else None]
    notes, when, p = listen(x, rate, low, high)
    top = np.percentile(p, 99.8)
    ax.pcolormesh(when + t0, notes, p, vmin=top - floor, vmax=top, cmap="magma", shading="nearest", rasterized=True)
    white = [n for n in range(low, high + 1) if NAMES[n % 12]]
    ax.set_yticks(white)
    ax.set_yticklabels([NAMES[n % 12] + (str(n // 12 - 1) if n % 12 == 0 else "") for n in white], fontsize=5)
    for n in range(low, high + 1):
        if n % 12 == 0:
            ax.axhline(n - 0.5, color=INK, lw=0.3, alpha=0.4)
    if bar > 0:
        for i in range(int(len(x) / rate / bar) + 2):
            at = i * bar
            if t0 <= at <= t0 + len(x) / rate:
                ax.axvline(at, color=LEFT, lw=1.0 if i % 4 == 0 else 0.4, alpha=0.6)
                if i % 4 == 0:
                    ax.text(at, high - 1.5, str(i + 1), color=LEFT, fontsize=8)
    ax.set_xlim(t0, t0 + len(x) / rate)


def rolls(out, title, files, low=33, high=96):
    if not files:
        return
    fig, ax = plt.subplots(len(files), 1, figsize=(22, 2.6 * len(files) + 0.5), squeeze=False)
    for a, (name, path) in zip(ax[:, 0], files):
        piano(a, path, low, high)
        a.set_title(name, loc="left", fontsize=10, color=INK, pad=3)
    fig.suptitle(title, x=0.01, ha="left", fontsize=12, color=INK)
    fig.tight_layout(h_pad=0.6, rect=(0, 0, 1, 1 - 0.3 / (2.6 * len(files) + 0.5)))
    fig.savefig(out, dpi=80)
    plt.close(fig)
    print(out)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("dir")
    ap.add_argument("--only")
    ap.add_argument("--secs", type=float, default=0.0)
    ap.add_argument("--cols", type=int, default=4)
    ap.add_argument("--roll")
    ap.add_argument("--from", dest="t0", type=float, default=0.0)
    ap.add_argument("--to", dest="t1", type=float, default=0.0)
    ap.add_argument("--low", type=int, default=28)
    ap.add_argument("--high", type=int, default=100)
    ap.add_argument("--bar", type=float, default=0.0)
    ap.add_argument("--out")
    a = ap.parse_args()
    here = sorted(f for f in os.listdir(a.dir) if f.endswith(".wav"))
    where = os.path.join(a.dir, "sheets")
    os.makedirs(where, exist_ok=True)
    full = lambda f: os.path.join(a.dir, f)
    bare = lambda f: f[:-4].removeprefix("sfx_").removeprefix("music_").replace("_", " ")

    if a.roll:
        fig, ax = plt.subplots(figsize=(24, 11))
        piano(ax, full(a.roll), a.low, a.high, a.t0, a.t1 or None, bar=a.bar)
        ax.set_title(f"{bare(a.roll)}  {a.t0:g} s on", loc="left")
        fig.tight_layout()
        out = a.out or os.path.join(where, "roll.png")
        fig.savefig(out, dpi=75)
        print(out)
        return
    if a.only:
        pick = [f for pat in a.only.split(",") for f in here if fnmatch.fnmatch(f, pat)]
        longest = max((len(load(full(f))[1]) / load(full(f))[0] for f in pick), default=1.0)
        sheet(a.out or os.path.join(where, "only.png"), a.only, [(bare(f), full(f)) for f in pick], a.secs or longest, a.cols, size=(4.6, 3.2))
        return

    # (what comes in kinds, five throats, three grounds, is drawn once for each)
    first = lambda names: [(n + k, full(f"sfx_{n}{k}_0.wav")) for n in names for k in ["", *"123456789"] if f"sfx_{n}{k}_0.wav" in here]
    # (a sound added since is drawn as well, at the end of the long ones)
    news = [f[4:-6] for f in here if fnmatch.fnmatch(f, "sfx_*_0.wav") and f[4:-6].rstrip("123456789") not in SHORT + ARMS + VISOR + LONG]
    five = [(bare(f), full(f)) for n in ["Hit", "Crit", "Kill", "Pickup", "Hurt", "Bonk"] for f in here if fnmatch.fnmatch(f, f"sfx_{n}_[0-2].wav")]
    sheet(os.path.join(where, "1_the_five_and_the_bonk.png"), "Eyes closed: hit, crit, kill, gem, hurt, and the bonk. Three takes of each (a gem has one, and is moved to pitch).", five, 0.9, 4)
    sheet(os.path.join(where, "2_quick.png"), "The quick ones, take 1, all on one clock", first(SHORT), 0.8, 6)
    sheet(os.path.join(where, "3_arms.png"), "What he hits them with, take 1, all on one clock", first(ARMS), 0.9, 5)
    sheet(os.path.join(where, "4_visor.png"), "The inside of the visor, and the man in it", first(VISOR), 0.7, 5)
    sheet(os.path.join(where, "5_long.png"), "The long ones, take 1, all on one clock", first(LONG + news), 4.6, 6)
    prizes = [(bare(f), full(f)) for n in ["LevelUp", "Boon"] for f in here if fnmatch.fnmatch(f, f"sfx_{n}_?.wav")]
    sheet(os.path.join(where, "6_a_level_and_a_present.png"), "A level, on each of its four floors, and something nice that is not a level", prizes, 2.2, 4)
    gems = [(bare(f), full(f)) for f in here if f.startswith("gems_")]
    rolls(os.path.join(where, "7_gems.png"), "Forty-six gems in a row on each world: up its own scale, then round and round the chorus", gems, 72, 112)
    order = [f"music_{t}_{s}.wav" for t in ["Title", "Moon", "Worm", "Mars", "DarkMoon", "Judge", "Home"] for s in ["calm", "horde", "boss", "static", "boss_static"]]
    # (with the recordings in, the two bosses have pieces of their own)
    for group, name in ((["Title", "Home"], "8_title_and_home"), (["Moon", "Worm"], "9_the_moon"), (["Mars"], "10_mars"), (["DarkMoon", "Judge"], "11_the_dark_moon")):
        rolls(os.path.join(where, f"{name}.png"), "Once round, and six seconds into the second time, so the join shows",
              [(bare(f), full(f)) for f in order if f in here and f.split("_")[1] in group])
    fights = [(bare(f), full(f)) for f in here if f.startswith("fight_") or f == "crowd.wav"]
    sheet(os.path.join(where, "12_fights.png"), "A run in two minutes: calm, horde, boss at 46 s, calm at 62, The Static at 90, death at 114", fights, 122, 1, size=(20, 2.6), floor=-80, ceil=-26)
    riot = [(bare(f), full(f)) for f in here if f.startswith("riot")]
    if riot:
        cues = "hurt, hurt again, whine, tag, roar, roar again, spore, chomp, slam, comet, The Static, a boss, a level, a prize"
        sheet(os.path.join(where, "13_a_riot.png"), f"The maddest crowd on record, without The Static and with it, and from 8 s on, every 3.7 s, what is about him: {cues}", riot, 56, 1, size=(20, 6), floor=-80, ceil=-26)


if __name__ == "__main__":
    sys.exit(main())
