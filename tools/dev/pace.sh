#!/bin/bash
# How a run goes for the bot, minute by minute: several seeds side by side, so that a change in
# the horde, the drops or the weapons can be told from luck. (No two runs are the same, even with
# the same seed: compare the columns, never two numbers.)
# Usage: pace.sh <name> [runs] [game args...]      BIN=<binary>  TICKS=5400  JOBS=3
#   pace.sh before 6 --planet mars        pace.sh after 6 --planet mars
# The raw logs stay in /tmp/astrobonk-pace/<name>-N.txt
BIN=$(readlink -f "${BIN:-./.astrobonk-bin}"); N=$1; R=${2:-6}; shift 2 2>/dev/null || shift $#
[ -n "$N" ] || { sed -n 2,8p "$0"; exit 2; }
O=/tmp/astrobonk-pace; mkdir -p $O
export BIN O N TICKS=${TICKS:-5400} ARGS="$*"
seq 1 "$R" | xargs -P "${JOBS:-3}" -I{} bash -c 'APPDATA=$(mktemp -d) nice -n 5 "$BIN" --headless $TICKS $ARGS --seed $((1000+{})) > "$O/$N-{}.txt" 2>&1'
python3 - "$O/$N" "$R" <<'PY'
import re, sys
base, n = sys.argv[1], int(sys.argv[2])
runs, ends = [], []
for i in range(1, n + 1):
    t = open(f"{base}-{i}.txt", errors="replace").read()
    line = r"t=\s*(\d+)s timer=\s*[\d.]+ lvl=(\d+) kills=(\d+) hp=(-?\d+) enemies=(\d+)"
    runs.append({int(m[1]): (int(m[2]), int(m[3]), int(m[4]), int(m[5])) for m in re.finditer(line, t)})
    m = re.search(r"phase=(\w+) level=(\d+) kills=(\d+)", t)
    ends.append(f"{m[1]} level {m[2]} kills {m[3]}" if m else "?")
    if "SMOKE OK" not in t:
        print(f"NOT OK: {base}-{i}.txt")
print("==", base.split("/")[-1])
last = max((max(r) for r in runs if r), default=0)
for k in [10, 20, 30, 40, 50] + list(range(60, last + 5, 20)):
    have = [r[min(r, key=lambda q: abs(q - k))] for r in runs if r and min(abs(q - k) for q in r) <= 4]
    if have:
        col = lambda j: " ".join(f"{x[j]:>4}" for x in have)
        print(f"{k:>4} s  {len(have)}/{n} there | kills {col(1)} | level {col(0)} | air {col(2)} | about {col(3)}")
print("ends:", "; ".join(ends))
PY
