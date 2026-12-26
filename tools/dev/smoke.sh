#!/bin/bash
# The headless smoke matrix against ./.astrobonk-bin (build first with build.sh).
# Usage: smoke.sh [extra args appended to every run]. Every line must say PASS.
# JOBS runs go side by side (default 3); each gets its own save directory. The last three walk the whole
# road, from the Moon to the garden (src/headless/road.rs), and are over long before their ticks are.
B=${BIN:-./.astrobonk-bin}
[ -x "$B" ] || { echo "no $B: run tools/dev/build.sh first"; exit 2; }
W=$(mktemp -d /tmp/astrobonk-smoke-XXXX)
one() { # <index> <args...>
  local i=$1; shift
  mkdir -p "$W/$i"
  APPDATA="$W/$i" timeout 400 "$B" "$@" > "$W/$i.log" 2>&1; local rc=$?
  if grep -q "SMOKE OK" "$W/$i.log" && [ $rc = 0 ]; then
    echo "PASS  $*  | $(grep -A1 "SMOKE SUMMARY" "$W/$i.log" | tail -1)"
  else
    echo "FAIL  $* (rc=$rc)"; grep -iE "panic|error|SMOKE|FAIL:" "$W/$i.log" | head -15; touch "$W/failed"
  fi
}
i=0
while read -r args; do
  while [ "$(jobs -rp | wc -l)" -ge "${JOBS:-3}" ]; do wait -n; done
  i=$((i+1)); one $i $args "$@" &
done <<'RUNS'
--headless 2400
--headless 2400 --coop2
--headless 1200 --fast-boss
--headless 1200 --fast-boss --planet mars
--headless 1200 --fast-boss --planet darkmoon
--headless 1200 --fast-boss --coop2
--headless 1200 --fast-boss --planet pebble
--headless 1200 --fast-boss --planet brrrr9
--headless 2400 --from pebble
--headless 20000 --journey
--headless 20000 --journey --coop2
--headless 20000 --journey --coop2 --guests
RUNS
wait
[ -e "$W/failed" ]; bad=$?
rm -rf "$W"
[ $bad = 1 ]
