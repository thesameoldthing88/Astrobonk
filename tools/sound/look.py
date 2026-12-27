#!/usr/bin/env python3
"""look.py out.png file [file ...]: waveform and spectrogram of each take, with the numbers that matter."""
import sys, subprocess, numpy as np
from PIL import Image, ImageDraw, ImageFont
from scipy import signal
SR = 44100
def load(f):
    raw = subprocess.run(["ffmpeg", "-v", "error", "-i", f, "-f", "f32le", "-ac", "2", "-ar", str(SR), "-"], capture_output=True, check=True).stdout
    return np.frombuffer(raw, "<f4").reshape(-1, 2).astype(np.float64)
def kweight(x):
    # ITU-R BS.1770 at 44.1 kHz, close enough for comparing takes
    b1, a1 = [1.5308412300498355, -2.6509799951536985, 1.1690790799210682], [1.0, -1.6636551132560204, 0.7125954280732254]
    b2, a2 = [1.0, -2.0, 1.0], [1.0, -1.9891696736297957, 0.9891990357870394]
    return signal.lfilter(b2, a2, signal.lfilter(b1, a1, x, axis=0), axis=0)
def loud(x, win=0.4):
    """loudest short stretch, in LUFS"""
    y = kweight(x) ** 2
    e = y.sum(axis=1)
    n = min(len(e), int(win * SR))
    c = np.concatenate([[0], np.cumsum(e)])
    m = (c[n:] - c[:-n]).max() / max(n, 1) if len(e) >= n and n else 0
    return -0.691 + 10 * np.log10(m + 1e-12)
def stats(x):
    m = x.mean(axis=1); a = np.abs(m); pk = np.abs(x).max()
    hot = np.nonzero(a > pk * 0.05)[0]
    on, off = (hot[0] / SR, hot[-1] / SR) if len(hot) else (0, 0)
    tp = np.argmax(a) / SR
    f, p = signal.welch(m, SR, nperseg=min(4096, len(m)))
    p = p + 1e-20
    cen = (f * p).sum() / p.sum()
    cum = np.cumsum(p) / p.sum(); lo, hi = f[np.searchsorted(cum, .05)], f[min(len(f) - 1, np.searchsorted(cum, .95))]
    side = ((x[:, 0] - x[:, 1]) ** 2).mean() / ((x ** 2).mean() + 1e-12)
    return dict(secs=len(x) / SR, peak=20 * np.log10(pk + 1e-9), lufs=loud(x), on=on, top=tp, off=off, centre=cen, lo=lo, hi=hi, wide=side, clip=int((np.abs(x) > 0.999).sum()))
def line(s):
    return f"{s['secs']:.2f}s pk{s['peak']:.1f} L{s['lufs']:.1f} on{s['on']*1000:.0f}ms top{s['top']*1000:.0f}ms end{s['off']*1000:.0f}ms f{s['centre']:.0f} ({s['lo']:.0f}-{s['hi']:.0f}) wide{s['wide']:.2f} clip{s['clip']}"
if __name__ == "__main__":
    out, files = sys.argv[1], sys.argv[2:]
    W, H = 420, 250
    cols = min(4, len(files)); rows = -(-len(files) // cols)
    sheet = Image.new("RGB", (W * cols, H * rows), (14, 16, 30)); d = ImageDraw.Draw(sheet)
    font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 10)
    for i, f in enumerate(files):
        x = load(f); m = x.mean(axis=1); s = stats(x); ox, oy = (i % cols) * W, (i // cols) * H
        print(f.split("/")[-1], line(s))
        n = 1024 if len(m) < 4 * SR else 2048
        F, T, S = signal.spectrogram(m, SR, nperseg=n, noverlap=n - max(64, len(m) // (W * 2)) if len(m) // (W * 2) < n else 0)
        S = 10 * np.log10(S + 1e-12); S = np.clip((S - S.max() + 80) / 80, 0, 1)
        fy = np.geomspace(60, 18000, 160); idx = np.clip(np.searchsorted(F, fy), 0, len(F) - 1)
        img = S[idx][::-1]
        rgb = np.stack([np.clip(img * 2.2 - .4, 0, 1), np.clip(img * 1.8 - .8, 0, 1), np.clip(img * 1.2, 0, 1) * (1 - .5 * img)], -1)
        im = Image.fromarray((rgb * 255).astype("uint8")).resize((W - 8, 160))
        sheet.paste(im, (ox + 4, oy + 60))
        k = np.linspace(0, len(m) - 1, W - 8).astype(int); w = max(1, len(m) // (W - 8))
        for j, a in enumerate(k):
            v = np.abs(m[a:a + w]).max() if a + 1 < len(m) else 0
            d.line([(ox + 4 + j, oy + 38 - v * 18), (ox + 4 + j, oy + 38 + v * 18)], fill=(120, 220, 200))
        d.text((ox + 4, oy + 2), f"{i+1}. {f.split('/')[-1][:44]}", fill=(255, 230, 150), font=font)
        d.text((ox + 4, oy + 224), line(s)[:78], fill=(200, 200, 220), font=font)
    sheet.save(out)
