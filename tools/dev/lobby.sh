#!/bin/bash
# An evening of two at the crash site: two windows over loopback, a pad that is not there in each
# (`tools/dev/pads/lobby-host.txt`, `lobby-guest.txt`). The guest comes the way a guest comes, by JOIN
# on the title and the address his save remembers, so a machine that takes minutes to start does not
# leave him in front of a door that has long been given up (`--join` knocks before anything is drawn).
#   tools/dev/lobby.sh PREFIX HOST_SAVE GUEST_SAVE [args for both windows]
# HOST_SAVE and GUEST_SAVE are folders with an astrobonk/save.json in them; they are copied. On a slow
# machine: --window 960x540 --picture 0.5. Knobs: PORT, LIMIT (seconds until it is given up), BIN,
# HOST_PAD, GUEST_PAD, DOOM (seconds after which the whole squad goes down).
PFX=$1; HOST=$2; GUEST=$3; shift 3
BIN=${BIN:-./.astrobonk-bin}; PORT=${PORT:-5311}; LIMIT=${LIMIT:-3600}
mkdir -p "$(dirname "$PFX")"
HOMES=(); SHOWS=(); X=(); P=()
for save in "$HOST" "$GUEST"; do
  h=$(mktemp -d /tmp/astrobonk-lobby-XXXX); cp -r "$save"/. "$h"/; HOMES+=("$h")
  n=$(for n in $(seq 110 199); do [ -e /tmp/.X$n-lock ] || { echo $n; break; }; done)
  Xvfb :$n -screen 0 1280x720x24 >/dev/null 2>&1 & X+=($!); SHOWS+=(":$n"); sleep 1.5
done
python3 -I - "${HOMES[1]}/astrobonk/save.json" "127.0.0.1:$PORT" <<'PY'
import json, sys
save = json.load(open(sys.argv[1])); save["last_address"] = sys.argv[2]; json.dump(save, open(sys.argv[1], "w"))
PY
DISPLAY=${SHOWS[0]} APPDATA=${HOMES[0]} "$BIN" --dev --hurry --host --port $PORT --autodrop --planet camp --netlog --doom ${DOOM:-40} \
  --pad ${HOST_PAD:-tools/dev/pads/lobby-host.txt} --photo-out "$PFX-host" "$@" > "$PFX-host.log" 2>&1 & P+=($!)
DISPLAY=${SHOWS[1]} APPDATA=${HOMES[1]} "$BIN" --dev --hurry --netlog \
  --pad ${GUEST_PAD:-tools/dev/pads/lobby-guest.txt} --photo-out "$PFX-guest" "$@" > "$PFX-guest.log" 2>&1 & P+=($!)
t=0
while [ $t -lt $LIMIT ] && { kill -0 ${P[0]} 2>/dev/null || kill -0 ${P[1]} 2>/dev/null; }; do
  sleep 5; t=$((t+5))
  # (one of them has not done what was written down for him: the other would wait until tomorrow)
  grep -q "PAD FAIL\|panicked" "$PFX-host.log" "$PFX-guest.log" && { sleep 10; break; }
done
kill "${P[@]}" 2>/dev/null; sleep 1; kill -9 "${P[@]}" 2>/dev/null; kill "${X[@]}" 2>/dev/null; rm -rf "${HOMES[@]}"
bad=0
for who in host guest; do
  echo "=== $who after ${t}s ($PFX-$who.log)"
  grep -E "PAD OK|PAD FAIL|panicked|MISHAP" "$PFX-$who.log" || echo "(he was not finished)"
  grep -q "PAD OK" "$PFX-$who.log" && ! grep -q "panicked\|MISHAP" "$PFX-$who.log" || bad=1
done
[ $bad = 0 ] && echo "LOBBY OK" || echo "LOBBY FAIL"
exit $bad
