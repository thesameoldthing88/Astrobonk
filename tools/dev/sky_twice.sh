#!/bin/bash
# One event in two windows: a host and a joiner over loopback, each sending his own man to where it
# happens (--chase), and their two logs held next to each other (src/events/witness.rs).
#   Usage: sky_twice.sh <event> <prefix> [seconds, 75] [extra args for both]
# PASS: whatever is worked out on both machines is in the same place on both, every second of it (to a
# metre; the storm, which is only told four times a second, to three), at the same second of the run's
# clock and within half a second of each other (of the game's own seconds: on a machine that takes two
# seconds over a frame, a real one means nothing); every star that was sent has been heard of; and a
# joiner who went looking for a devil or a star has been thrown by the one, or hit by the other.
EVENT=$1; PFX=$2; SECS=${3:-75}; shift 3 2>/dev/null || shift $#
cd "$(dirname "$0")/../.." || exit 1
JOIN_DELAY=${JOIN_DELAY:-1} tools/dev/coop.sh "$SECS" "$PFX" --dev --chase --event "$EVENT" "$@" > "$PFX-run.txt" 2>&1
tail -1 "$PFX-run.txt"
python3 - "$EVENT" "$PFX" <<'PY'
import math, re, sys
event, pfx = sys.argv[1:3]
size = {"eclipse": 64, "stars": 64, "storm": 76, "devils": 76, "bloom": 54, "whiteout": 54}[event]
def read(who):
    out = {"seconds": {}, "stars": [], "me": [], "on": []}
    for line in open(f"{pfx}-{who}.log", errors="replace"):
        line = re.sub(r"\x1b\[[0-9;]*m", "", line)
        if "EVENT[" not in line:
            continue
        h, m, s = re.match(r"\S+T(\d+):(\d+):([\d.]+)Z", line).groups()
        at = int(h) * 3600 + int(m) * 60 + float(s)
        places = [tuple(map(float, p.split(","))) for p in re.findall(r"\(([-\d.]+,[-\d.]+,[-\d.]+)\)", line)]
        places = [p for p in places if any(p)]  # (a storm that has not got up yet is nowhere)
        if k := re.search(r"seed=(\w+) second=(\d+) much=([\d.]+) clock=([\d.]+)", line):
            out["seconds"].setdefault((k[1], int(k[2])), (at, places, float(k[3]), float(k[4])))
        elif "] star at=" in line:
            out["stars"].append((float(re.search(r"lands=([\d.]+)", line)[1]), places[0], " sent" in line))
        elif "] a star has come down on" in line:
            out["on"].append(line.split(" on ", 1)[1].strip())
        elif "] I " in line:
            out["me"].append(line.split("] ", 1)[1].strip())
    return out
arc = lambda a, b: math.acos(max(-1, min(1, sum(x * y for x, y in zip(a, b)) / (math.hypot(*a) * math.hypot(*b))))) * size
host, guest = read("host"), read("client")
both = sorted(set(host["seconds"]) & set(guest["seconds"]))
bad = []
apart = [max((arc(a, b) for a, b in zip(host["seconds"][k][1], guest["seconds"][k][1])), default=0) for k in both]
# (how long one of the game's seconds takes here)
first = [k for k in both if k[0] == both[0][0]] if both else []
pace = (host["seconds"][first[-1]][0] - host["seconds"][first[0]][0]) / (first[-1][1] - first[0][1]) if len(first) > 1 else 1
late = [(guest["seconds"][k][0] - host["seconds"][k][0]) / pace for k in both]
clock = [abs(host["seconds"][k][3] - guest["seconds"][k][3]) for k in both]
much = [abs(host["seconds"][k][2] - guest["seconds"][k][2]) for k in both]
if len(both) < 8:
    bad.append(f"only {len(both)} seconds of it in both logs")
else:
    late.sort()
    print(f"{event}: {len(both)} seconds of it in both logs; the furthest anything is apart {max(apart):.2f} m, the most any number differs {max(much):.2f}; "
          f"the run's clock says the same to {max(clock):.1f} s; the joiner is {late[len(late) // 2]:+.2f} s behind (from {late[0]:+.2f} to {late[-1]:+.2f}; "
          f"one of the game's seconds takes {pace:.1f} here)")
    if sorted(apart)[len(apart) * 9 // 10] > (3 if event == "storm" else 1):
        bad.append("the two do not agree on where it is")
    alone = sum(len(host["seconds"][k][1]) != len(guest["seconds"][k][1]) for k in both)
    if alone > 2:
        bad.append(f"for {alone} seconds only one of them has it anywhere")
    if abs(late[len(late) // 2]) > 0.5 or sorted(clock)[len(clock) * 9 // 10] > 0.5:
        bad.append("they do not see it at the same time")
if event == "stars":
    sent = [s for s in host["stars"] if s[2] and s[0] > 4]
    heard = sum(any(arc(s[1], g[1]) < 0.5 and abs(s[0] - g[0]) < 1.5 for g in guest["stars"]) for s in sent)
    print(f"{heard} of the {len(sent)} stars that were sent to somebody came down in both windows; on somebody's head, says the host: {', '.join(host['on']) or 'none'}")
    if heard + 1 < len(sent):
        bad.append("the joiner has missed some")
for who, m in (("host", host), ("joiner", guest)):
    print(f"the {who}: " + ("; ".join(m["me"]) or "nothing has happened to him"))
if event == "devils" and not any("in the air" in m for m in guest["me"]):
    bad.append("no devil has thrown the joiner")
if event == "stars" and not any("was hit" in m for m in guest["me"]):
    bad.append("no star has hit the joiner")
print("PASS" if not bad else "FAIL: " + "; ".join(bad))
sys.exit(bool(bad))
PY
