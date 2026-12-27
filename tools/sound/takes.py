#!/usr/bin/env python3
"""takes.py [--png sheet.png] [--pitch] [--ear] id-or-file ...: judge takes side by side. One line of numbers each, a contact sheet of
waveforms and spectrograms (look at it with Read), the pitch of single notes, and what a sound-recognition model takes them for."""
import sys, os, argparse, numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from kit import *
ap = argparse.ArgumentParser(); ap.add_argument("--png"); ap.add_argument("--pitch", action="store_true"); ap.add_argument("--ear", action="store_true"); ap.add_argument("takes", nargs="+")
a = ap.parse_args(); xs = []
for t in a.takes: xs.append(load(t) if os.path.exists(t) else gen(t))
if a.ear: from ear import hear
for i, (t, x) in enumerate(zip(a.takes, xs), 1):
    f = facts(x); s = f"{i:2} {os.path.basename(t)[:24]:24} {f['secs']:5.2f}s on{f['on']:5.0f} att{f['attack']:5.0f}ms end{f['end']:5.2f}s loud{f['loud']:6.1f} pk{f['peak']:6.1f} {f['low']:5.0f}-{f['high']:5.0f}Hz ctr{f['centre']:5.0f} wide{f['wide']:.2f}" + (f" CLIP{f['clipped']}" if f["clipped"] > 3 else "")
    if a.pitch: r, c = root(x); s += f"  note {r:.2f} ({c:.2f})" if r else "  no note"
    print(s)
    if a.ear:
        p = t if os.path.exists(t) else glob.glob(os.path.join(GEN, t + ".*"))[0]; print("     hears:", ", ".join(f"{n} {v:.2f}" for n, v in hear(p)))
if a.png:
    from PIL import Image, ImageDraw, ImageFont
    W, H = 380, 210; cols = min(4, len(xs)); rows = -(-len(xs) // cols); im = Image.new("RGB", (W * cols, H * rows), (14, 16, 30)); d = ImageDraw.Draw(im); font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 11)
    for i, (t, x) in enumerate(zip(a.takes, xs)):
        ox, oy = i % cols * W, i // cols * H; m = x.mean(0); n = 1024 if len(m) < 4 * SR else 2048; F, T, S = signal.spectrogram(np.pad(m, (n // 2, n // 2)), SR, nperseg=n, noverlap=n - max(64, min(n, len(m) // (W * 2))))
        S = 10 * np.log10(S + 1e-12); S = np.clip((S - S.max() + 78) / 78, 0, 1); fy = np.geomspace(60, 18000, 130); img = S[np.clip(np.searchsorted(F, fy), 0, len(F) - 1)][::-1]
        rgb = np.stack([np.clip(img * 2.2 - .4, 0, 1), np.clip(img * 1.8 - .8, 0, 1), np.clip(img * 1.2, 0, 1) * (1 - .5 * img)], -1); im.paste(Image.fromarray((rgb * 255).astype("uint8")).resize((W - 8, 130)), (ox + 4, oy + 60))
        w = max(1, len(m) // (W - 8)); pk = max(peak(x), 1e-6)
        for j in range(W - 8): v = np.abs(m[j * w:(j + 1) * w]).max(initial=0) / pk; d.line([(ox + 4 + j, oy + 38 - v * 18), (ox + 4 + j, oy + 38 + v * 18)], fill=(120, 220, 200))
        d.text((ox + 4, oy + 3), f"{i + 1}. {os.path.basename(t)[:30]}   {secs(x):.2f} s", fill=(255, 230, 150), font=font)
        s = secs(x); step = next((q for q in (.05, .1, .2, .5, 1, 2, 5, 10, 20) if s / q <= 8), 30)
        for k in np.arange(0, s, step): px = ox + 4 + k / s * (W - 8); d.line([(px, oy + 190), (px, oy + 194)], fill=(200, 200, 220)); d.text((px + 1, oy + 193), f"{k:g}", fill=(160, 160, 190), font=font)
    im.save(a.png); print("sheet:", a.png)
