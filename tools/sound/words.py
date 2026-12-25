#!/usr/bin/env python3
"""words.py [--say "the line"] id ...: what a speech take really says, with times. Flags direction tags that were read out loud
(a silent tag takes no time) and, with --say, words that are missing or extra. Run fetch.py first."""
import json, os, re, sys, argparse, difflib
H = os.path.dirname(os.path.abspath(__file__)); man = json.load(open(H + "/manifest.json"))
ap = argparse.ArgumentParser(); ap.add_argument("--say"); ap.add_argument("ids", nargs="+"); a = ap.parse_args()
norm = lambda s: re.sub(r"[^a-z0-9']", "", s.lower().replace("\u2019", "'"))
for g in a.ids:
    m = man.get(g) or {}; w = m.get("words")
    if not w: print(g, "no word timings: run tools/fetch.py after the status reply"); continue
    tag = False; cur = ''; said, loud, out = [], [], []
    for t, s, e in w:
        opens = t.lstrip().startswith("["); tag = tag or opens; cur = t if opens else cur + " " + t
        if tag:
            quiet = re.search(r"paus|sigh|breath|hale|chuckl|laugh|hum|gasp|clear|sniff|whisper|shiver|groan|grunt", cur.lower() + t.lower())
            if e - s > 0.15 and not quiet: loud.append(f"{t} ({e - s:.2f} s)")
        else: said.append(norm(t)); out.append(f"{t}@{s:.2f}-{e:.2f}")
        if t.rstrip(".,!?").endswith("]"): tag = False
    print(g, f"{m.get('secs')} s |", " ".join(out)); 
    if loud: print("   !! a tag may have been spoken:", ", ".join(loud))
    if a.say:
        want = [x for x in (norm(q) for q in re.sub(r"\[[^\]]*\]", " ", a.say).split()) if x]; said = [x for x in said if x]
        for op, i, j, k, l in difflib.SequenceMatcher(None, want, said).get_opcodes():
            if op != "equal": print("   !!", op, "wanted", want[i:j], "said", said[k:l])
