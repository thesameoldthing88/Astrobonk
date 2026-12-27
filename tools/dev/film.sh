#!/bin/bash
# Film a scene of the REAL game at a fixed 30 fps, however slowly it draws (src/film.rs), and cut
# the frames into <prefix>.mp4 plus a contact sheet <prefix>-sheet.png.
# Usage: film.sh <scene> <prefix> [game args...]     e.g. film.sh kill /tmp/shots/kill --planet mars
#   COLS=4 TILE=480x270 lay out the sheet; SIZE=1920x1080 for a bigger window; LIMIT=secs of patience
#   SOUND=1 records what it sounds like as well and puts it on the film (not with --every)
SCENE=$1; PFX=$2; shift 2
mkdir -p "$(dirname "$PFX")"; rm -f "$PFX"-[0-9][0-9][0-9][0-9].png
DF=$(mktemp)
Xvfb -displayfd 3 -screen 0 ${SIZE:-1280x720}x24 3>"$DF" >/dev/null 2>&1 & XPID=$!
for _ in $(seq 50); do [ -s "$DF" ] && break; sleep 0.1; done
D=$(cat "$DF"); rm -f "$DF"; [ -n "$D" ] || { echo "Xvfb did not start"; exit 2; }
export RUST_BACKTRACE=1 DISPLAY=:$D APPDATA=${APPDATA:-$(mktemp -d /tmp/astrobonk-film-XXXX)}
TAPE=(); SND=(); [ -n "$SOUND" ] && TAPE=(--tape "$PFX.wav") && SND=(-i "$PFX.wav" -c:a aac -b:a 192k -shortest)
timeout ${LIMIT:-110} ${BIN:-./.astrobonk-bin} --dev --autodrop --film "$SCENE" --photo-out "$PFX" --window ${SIZE:-1280x720} "${TAPE[@]}" "$@" > "$PFX.log" 2>&1
kill $XPID 2>/dev/null
grep -E "^FILM|panicked|B0001" "$PFX.log"
N=$(ls "$PFX"-[0-9][0-9][0-9][0-9].png 2>/dev/null | wc -l); [ "$N" -gt 0 ] || { echo "no frames"; tail -5 "$PFX.log"; exit 1; }
STEP=$(( (N + 11) / 12 ))
montage $(ls "$PFX"-[0-9][0-9][0-9][0-9].png | awk "NR % $STEP == 1 || $STEP == 1") -tile ${COLS:-3}x -geometry ${TILE:-640x360}+3+3 "$PFX-sheet.png"
# (with --every the film runs faster than the game did; what measures it has to know)
E=$(printf '%s\n' "$@" | grep -x -A1 -- --every | tail -1); PACE=$(awk -v e="${E:-1}" 'BEGIN{printf "%.3g", 30/(e>1?e:1)}')
command -v ffmpeg >/dev/null && ffmpeg -loglevel error -y -framerate 30 -i "$PFX-%04d.png" "${SND[@]}" -metadata comment="pictures in a second of play: $PACE" -c:v libx264 -pix_fmt yuv420p -crf 20 "$PFX.mp4"
echo "RESULT: $N frames -> $PFX-sheet.png $PFX.mp4"
