#!/usr/bin/env python3
"""fetch.py reply.json ...: put finished takes on the shelf. A reply is what ElevenLabs answers about a run or a generation
(its connector's `creative_get_flow_run_status`, `creative_get_generations`), saved to a file. Every take in it that has a
link goes to gen/<generation id>.<ext>, and manifest.json learns the words it was asked for in. The links die after a day; the ids
do not, so to get an old take back, ask about its id again and give the new answer to this.
fetch.py --missing: which takes the ledgers need that are not in gen/."""
import glob, json, os, re, subprocess, sys
HERE = os.path.dirname(os.path.abspath(__file__))
GEN, MAN = os.path.join(HERE, "gen"), os.path.join(HERE, "manifest.json")
man = json.load(open(MAN)) if os.path.exists(MAN) else {}
os.makedirs(GEN, exist_ok=True)
have = lambda g: bool(glob.glob(os.path.join(GEN, g + ".*")))

def everything(x):
    """every dictionary anywhere in a reply"""
    if isinstance(x, dict):
        yield x
        for v in x.values(): yield from everything(v)
    elif isinstance(x, list):
        for v in x: yield from everything(v)

if "--missing" in sys.argv:
    need = sorted({i for f in glob.glob(HERE + "/lanes/*.json") for r in json.load(open(f)) for i in r.get("ids", [])})
    gone = [i for i in need if not have(i)]
    print(f"{len(need)} takes are used, {len(gone)} are not here"); [print(i, "|", (man.get(i) or {}).get("prompt", "")[:110]) for i in gone]
    sys.exit()

links, facts = {}, {}
for path in sys.argv[1:]:
    text = open(path, errors="replace").read()
    for d in everything(json.loads(text[text.index("{"):])):
        g = d.get("generation_id")
        if not g: continue
        url = d.get("fallback_download_url") or d.get("download_url") or d.get("url")
        if url: links.setdefault(g, url)
        if d.get("prompt"):
            facts[g] = dict(prompt=d["prompt"], secs=d.get("duration_secs"), model=d.get("model_id"), settings={s["label"]: s["value"] for s in d.get("settings") or []},
                            voice=(d.get("voice") or {}).get("voice_id"), words=[[w["text"], round(w["start"], 3), round(w["end"], 3)] for w in d.get("words") or []])
new = 0
for g, url in links.items():
    if have(g) or not re.fullmatch(r"[A-Za-z0-9]+", g) or not url.startswith("https://"): continue
    ext = re.search(r"\.(mp3|wav|ogg|mp4)\b", url.split("?")[0]); out = os.path.join(GEN, f"{g}.{ext[1] if ext else 'mp3'}")
    r = subprocess.run(["curl", "-sSfL", "--retry", "3", "-o", out + ".part", url], capture_output=True, text=True)
    if r.returncode: print("FAILED", g, r.stderr.strip()[:200]); continue
    os.rename(out + ".part", out); new += 1
for g, f in facts.items(): man[g] = {**man.get(g, {}), **{k: v for k, v in f.items() if v}}
json.dump(man, open(MAN + ".tmp", "w"), indent=1, ensure_ascii=False); os.replace(MAN + ".tmp", MAN)
print(f"{new} new takes, {len(man)} in the manifest")
