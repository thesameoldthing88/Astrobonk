#!/usr/bin/env python3
"""bank.py out.bank [--quality 6] [--draft]: seal every finished recording (lanes/*.json, out/*.wav) into the one file the game carries.
Layout: b"ABNK1\\n", u32 length, that much JSON [{name, take, at, len, ...facts}], then the Ogg Vorbis files back to back.
--draft also takes recordings that no ledger mentions yet, for trying things out before a lane is finished."""
import sys, os, re, json, glob, struct, subprocess, concurrent.futures as cf, argparse
import numpy as np, soundfile as sf, pyloudnorm
ROOT = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, ROOT); import kit, small
LONG = r"v_|fight_|boss_|bed_|air_|drums_|murmur_|hum|static|shop|i_|m_"      # speech, music, instruments and his own voice are left as they were played
ap = argparse.ArgumentParser(); ap.add_argument("out"); ap.add_argument("--quality", type=float, default=6); ap.add_argument("--draft", action="store_true"); a = ap.parse_args()
rows = []
for f in sorted(glob.glob(ROOT + "/lanes/*.json")):
    for r in json.load(open(f)): r["lane"] = os.path.basename(f)[:-5]; rows.append(r)
seen = {}
for r in rows:
    k = (r["name"], r["take"])
    if k in seen: sys.exit(f"{k} is in both {seen[k]} and {r['lane']}")
    seen[k] = r["lane"]
if a.draft:
    for f in sorted(glob.glob(ROOT + "/out/*.wav")):
        m = re.fullmatch(r"(.+)_(\d+)", os.path.basename(f)[:-4])
        if m and (m[1], int(m[2])) not in seen:
            rows.append(dict(name=m[1], take=int(m[2]), secs=round(sf.info(f).duration, 3), lane="draft", **({"loop": True} if re.match(r"hold_|air_|murmur_|fight_|boss_|drums_|bed_|static$|shop$|beam$", m[1]) else {})))
    facts = json.load(open(ROOT + "/seal/facts.json")) if os.path.exists(ROOT + "/seal/facts.json") else {}
    for r in rows: r.update({k: v for k, v in facts.get(f"{r['name']}_{r['take']}", {}).items() if r["lane"] == "draft"})
    print("draft:", sum(r["lane"] == "draft" for r in rows), "recordings that are in no ledger")
def press(r):
    q = r.get("quality", a.quality); x = f"{ROOT}/out/{r['name']}_{r['take']}.wav"
    y, sr = sf.read(x, always_2d=True); tmp = None
    if not re.match(LONG, r["name"]):                          # an effect: heard on a laptop too, and it starts from nothing
        z, was, now = small.carry(y.T.copy()); n = min(22, z.shape[1])
        if not r.get("loop"): z[:, :n] *= np.linspace(0, 1, n) ** 2
        if was != now: print(f"  {r['name']}_{r['take']}: a laptop lost {was:.1f} dB of it, now {now:.1f}")
        y = z.T; tmp = f"{a.out}.{r['name']}_{r['take']}.wav"; sf.write(tmp, y, sr, subtype="PCM_24"); x = tmp
    r["secs"] = round(len(y) / sr, 4); r["loud"] = round(float(kit.loudness(y.T)), 1)
    if len(y) > 0.5 * sr:                                      # (a line of speech is levelled by this too: a gasp in it is not how loud it is)
        lufs = float(pyloudnorm.Meter(sr).integrated_loudness(y))
        if np.isfinite(lufs): r["lufs"] = round(lufs, 1)
    mono = ["-ac", "1"] if r.get("mono") or float(np.abs(y[:, 0] - y[:, 1]).max()) < 1e-5 else []
    p = subprocess.run(["ffmpeg", "-v", "error", "-i", x, *mono, "-map_metadata", "-1", "-c:a", "libvorbis", "-q:a", str(q), "-f", "ogg", "-"], capture_output=True)
    if tmp: os.remove(tmp)
    if p.returncode: sys.exit(p.stderr.decode()[:300])
    return p.stdout
rows.sort(key=lambda r: (r["name"], r["take"]))
with cf.ThreadPoolExecutor(3) as ex: blobs = list(ex.map(press, rows))
at = 0; index = []
for r, b in zip(rows, blobs):
    keep = {k: v for k, v in r.items() if k not in ("ids", "why", "lane", "quality", "mono", "slow", "notes", "seam")}
    index.append({**keep, "at": at, "len": len(b)}); at += len(b)
head = json.dumps(index, separators=(",", ":"), ensure_ascii=False).encode()
with open(a.out + ".tmp", "wb") as f: f.write(b"ABNK1\n" + struct.pack("<I", len(head)) + head); [f.write(b) for b in blobs]
os.replace(a.out + ".tmp", a.out); print(f"{len(rows)} recordings, {len(set(r['name'] for r in rows))} names, {os.path.getsize(a.out)/1e6:.1f} MB -> {a.out}")
