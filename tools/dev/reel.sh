#!/bin/bash
# Film the front of house, or the panels of a run, at a fixed 30 fps however slowly it draws
# (src/ui/reel.rs), and cut the frames into <prefix>.mp4 plus a contact sheet <prefix>-sheet.png.
# Usage: reel.sh <prefix> --visit title/5,wardrobe/2        (how long each stop is filmed, in seconds)
#        reel.sh <prefix> --autodrop --tour cards:3 --hands 2:Digit2
#   EVERY=2 keeps every second frame; COLS=4 TILE=480x270 SHOW=24 lay out the sheet;
#   LIMIT=secs of patience; APPDATA=<dir> for a save with something in it
PFX=$1; shift
mkdir -p "$(dirname "$PFX")"; rm -f "$PFX"-[0-9][0-9][0-9][0-9].png
DF=$(mktemp)
Xvfb -displayfd 3 -screen 0 ${SIZE:-1280x720}x24 3>"$DF" >/dev/null 2>&1 & XPID=$!
for _ in $(seq 50); do [ -s "$DF" ] && break; sleep 0.1; done
D=$(cat "$DF"); rm -f "$DF"; [ -n "$D" ] || { echo "Xvfb did not start"; exit 2; }
export RUST_BACKTRACE=1 DISPLAY=:$D APPDATA=${APPDATA:-$(mktemp -d /tmp/astrobonk-reel-XXXX)}
timeout ${LIMIT:-300} ./.astrobonk-bin --dev --reel --every ${EVERY:-1} --photo-out "$PFX" "$@" > "$PFX.log" 2>&1
kill $XPID 2>/dev/null
grep -E "panicked|B0001" "$PFX.log"
N=$(ls "$PFX"-[0-9][0-9][0-9][0-9].png 2>/dev/null | wc -l); [ "$N" -gt 0 ] || { echo "no frames"; tail -5 "$PFX.log"; exit 1; }
STEP=$(( (N + ${SHOW:-24} - 1) / ${SHOW:-24} ))
montage $(ls "$PFX"-[0-9][0-9][0-9][0-9].png | awk "NR % $STEP == 1 || $STEP == 1") -tile ${COLS:-4}x -geometry ${TILE:-480x270}+3+3 "$PFX-sheet.png"
command -v ffmpeg >/dev/null && ffmpeg -loglevel error -y -framerate $((30 / ${EVERY:-1})) -i "$PFX-%04d.png" -c:v libx264 -pix_fmt yuv420p -crf 20 "$PFX.mp4"
echo "RESULT: $N frames -> $PFX-sheet.png $PFX.mp4"
