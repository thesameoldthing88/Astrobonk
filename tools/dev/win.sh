#!/bin/bash
# Run ./.astrobonk-bin WINDOWED on a private virtual display (software Vulkan, ~5-15 fps),
# screenshot every 8 s (EVERY=n changes it), and report panics.
# Usage: win.sh <seconds> <shot_prefix> [game args...]       SIZE=1920x1080 for a bigger window
# Screenshots land at <shot_prefix>-<t>s.png. While it runs, drive input from another command with
#   DISPLAY=$(cat <shot_prefix>.display) xdotool key e
#
# PHOTO MODE: to look at the WORLD, let the game pose its own pictures (no HUD, no horde):
#   win.sh 60 <shot_prefix> --dev --autodrop --photo LIST [--planet mars|darkmoon] [--seed N]
# LIST is comma-separated shots, NAME[:ARG][@noon|morning|dusk|night]:
#   space[:DEG]     the whole planet, DEG degrees round from its face, that side in its best light
#                   (space@dusk: half lit; space@night: against the sun, with its halo)
#   crash crashlow  the crash site: the game's camera / a low tripod
#   noon dusk night the game's camera under that light;   play:0..23  spots all over the world
#   earth sun       a low horizon with the Earth / the sun over it
#   look:NAME[/DEG] a landmark by name prefix (look:? logs the names)
#   chest mimic cache shady greed magnet moai microwave cage charge pot silver teleporter  close-ups
#                   (:DEG round from the lit side, or :open, :spent, :60% for a ring that far on)
#   rail plant[:near] crawl[:60%]  the end of a grind rail / a plant with opinions / The Crawl
#   storm[:M]       Mars's dust storm, from M metres off its middle (36 outside it, 8 inside)
#   at:X/Y/Z[/DEG]  any direction from the core;   all, walk  ready-made rolls
# Pictures land at <shot_prefix>-NN-<shot>.png and the run ends itself after the last one. Each
# shot logs "PHOTO <name> wall_ms= cpu_ms= meshes=": cpu_ms (per frame, all threads) is the
# number to compare between two builds, wall_ms depends on who else is using the machine.
# --photo-size 640x360 for thumbnails (1920x1080 for a wall), --photo-quick for a contact sheet of
# many shots in a minute (its timings mean nothing). --photo-time saves no pictures and only times:
# name the same shot six times over, and let the two builds take turns.
#
# Everything else that poses its own pictures works the same way and ends itself too:
#   win.sh 300 <shot_prefix> --dev --gallery horde,horde-boss,suits   (src/gallery.rs has the sheets)
#   win.sh 300 <shot_prefix> --dev --visit title,wardrobe,where       (src/ui/visit.rs has the stops)
# And so does somebody who plays, with a pad that is not there (src/input/robot.rs has the language):
#   win.sh 7200 <shot_prefix> --dev --hurry --pad tools/dev/pads/evening.txt
#   win.sh 7200 <shot_prefix> --dev --autodrop --hurry --reach      every page, and whether a pad gets everywhere on it
SECS=$1; PFX=$2; shift 2
mkdir -p "$(dirname "$PFX")"
PHOTO=; case " $* " in *" --photo "*|*" --gallery "*|*" --visit "*|*" --pad "*|*" --reach "*) PHOTO=1; EVERY=1; case " $* " in *" --photo-out "*) ;; *) set -- "$@" --photo-out "$PFX";; esac;; esac
# Xvfb picks the display itself: two runs started together used to choose the same number and
# photograph each other's window
DF=$(mktemp)
Xvfb -displayfd 3 -screen 0 ${SIZE:-1280x720}x24 3>"$DF" >/dev/null 2>&1 & XPID=$!
for _ in $(seq 50); do [ -s "$DF" ] && break; sleep 0.1; done
D=$(cat "$DF"); rm -f "$DF"; [ -n "$D" ] || { echo "Xvfb did not start"; exit 2; }
echo ":$D" > "$PFX.display"
export RUST_BACKTRACE=1 DISPLAY=:$D APPDATA=${APPDATA:-$(mktemp -d /tmp/astrobonk-win-XXXX)}
${BIN:-./.astrobonk-bin} "$@" --window ${SIZE:-1280x720} > "$PFX.log" 2>&1 & GPID=$!
t=0
while [ $t -lt $SECS ] && kill -0 $GPID 2>/dev/null; do sleep ${EVERY:-8}; t=$((t+${EVERY:-8})); [ -n "$PHOTO" ] || import -window root "$PFX-${t}s.png" 2>/dev/null; done
kill $GPID 2>/dev/null; sleep 0.5; kill -9 $GPID 2>/dev/null; kill $XPID 2>/dev/null
echo "--- log: $PFX.log ($(wc -l < "$PFX.log") lines); screenshots: $(ls $PFX-*.png 2>/dev/null | tr '\n' ' ')"
[ -n "$PHOTO" ] && grep -oE "(PHOTO|GALLERY|VISIT|PAD|REACH) .*" "$PFX.log"
grep -E "panicked|ERROR|B0001" "$PFX.log" | grep -v "error setting XSETTINGS" | head -20
grep -qE "panicked|MISHAP" "$PFX.log" && { echo "RESULT: PANIC"; grep -E -A12 "panicked|MISHAP" "$PFX.log" | head -30; exit 1; }
echo "RESULT: ran ${t}s without panic"
