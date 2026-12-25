#!/bin/bash
# Run ./.astrobonk-bin WINDOWED on a private virtual display (software Vulkan, ~5-15 fps),
# screenshot every 8 s (EVERY=n changes it), and report panics.
# Usage: win.sh <seconds> <shot_prefix> [game args...]       SIZE=1920x1080 for a bigger window
# Screenshots land at <shot_prefix>-<t>s.png. While it runs, drive input from another command with
#   DISPLAY=$(cat <shot_prefix>.display) xdotool key e
SECS=$1; PFX=$2; shift 2
mkdir -p "$(dirname "$PFX")"
# Xvfb picks the display itself: two runs started together used to choose the same number and
# photograph each other's window
DF=$(mktemp)
Xvfb -displayfd 3 -screen 0 ${SIZE:-1280x720}x24 3>"$DF" >/dev/null 2>&1 & XPID=$!
for _ in $(seq 50); do [ -s "$DF" ] && break; sleep 0.1; done
D=$(cat "$DF"); rm -f "$DF"; [ -n "$D" ] || { echo "Xvfb did not start"; exit 2; }
echo ":$D" > "$PFX.display"
export DISPLAY=:$D APPDATA=${APPDATA:-$(mktemp -d /tmp/astrobonk-win-XXXX)}
./.astrobonk-bin "$@" > "$PFX.log" 2>&1 & GPID=$!
t=0
while [ $t -lt $SECS ] && kill -0 $GPID 2>/dev/null; do sleep ${EVERY:-8}; t=$((t+${EVERY:-8})); import -window root "$PFX-${t}s.png" 2>/dev/null; done
kill $GPID 2>/dev/null; sleep 0.5; kill -9 $GPID 2>/dev/null; kill $XPID 2>/dev/null
echo "--- log: $PFX.log ($(wc -l < "$PFX.log") lines); screenshots: $(ls $PFX-*s.png 2>/dev/null | tr '\n' ' ')"
grep -E "panicked|ERROR|B0001" "$PFX.log" | grep -v "error setting XSETTINGS" | head -20
grep -q "panicked" "$PFX.log" && { echo "RESULT: PANIC"; grep -A12 "panicked" "$PFX.log" | head -30; exit 1; }
echo "RESULT: ran ${t}s without panic"
