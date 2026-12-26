#!/bin/bash
# Cross-compile the checkout in the CURRENT DIRECTORY for Windows (x86_64) and pack it as a zip
# somebody can double-click. Needs setup.sh to have been run with WINDOWS=1 (mingw-w64, wine
# and the rust target). Usage: windows.sh <out.zip>
#                              windows.sh --check     (only: does it compile? about a minute)
# Nobody but Windows ever compiles what stands under #[cfg(windows)], so run --check after touching it.
# Proves the exe before packing it: it is from this build and no older one, it has its icon and opens no
# console, it imports nothing but DLLs every Windows has, and under wine the headless smoke passes and the
# title comes up in a window (<out>-title.png).
set -e -o pipefail
OUT=${1:?usage: windows.sh <out.zip> | --check}
MAIN=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$MAIN/target}
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
T=x86_64-pc-windows-gnu
# (everything it makes on the way: what an exe imports is 100 MB of text, a wine prefix 700 MB)
TMP=$(mktemp -d); trap 'rm -rf "$TMP"' EXIT
LOG=$TMP/cargo.log
winpath() { echo "Z:$(realpath "$1" | tr / '\\')"; } # how wine calls a file of ours
make() { # cargo's own verdict counts, not that of whatever trims its words
  nice -n 5 cargo "$@" --profile playtest --target $T --message-format=short > "$LOG" 2>&1 && rc=0 || rc=$?
  grep -vE "^\s+(Compiling|Checking|Downloaded|Downloading)|warning: " "$LOG" | tail -n 40 || true
  [ $rc = 0 ] || { echo "WINDOWS BUILD FAILED (rc=$rc)"; exit $rc; }
}
if [ "$OUT" = --check ]; then make check; echo "WINDOWS CHECK OK ($(git rev-parse --short HEAD))"; exit 0; fi
EXE=$CARGO_TARGET_DIR/$T/playtest/astrobonk.exe
# the last one out of the way: a build that fails must leave nothing behind that could be packed
rm -f "$EXE" "$OUT"
make build
[ -f "$EXE" ] || { echo "no exe built"; exit 1; }
# (into files first: grep -q hangs up as soon as it has found something, and under pipefail the program
# that was still talking to it then counts as failed)
HEAD=$TMP/head.txt; PARTS=$TMP/parts.txt
x86_64-w64-mingw32-objdump -p "$EXE" > "$HEAD"; x86_64-w64-mingw32-objdump -h "$EXE" > "$PARTS"
grep -q "\.rsrc" "$PARTS" || { echo "the exe has no icon (build.rs, .rsrc)"; exit 1; }
grep -q "^Subsystem.*Windows GUI" "$HEAD" || { echo "the exe would open a console window"; exit 1; }
echo "imports: $(sed -n 's/.*DLL Name: //p' "$HEAD" | sort -fu | tr '\n' ' ')"
if grep -iE "DLL Name: (libgcc|libstdc|libwinpthread)" "$HEAD"; then
  echo "exe needs a mingw runtime DLL Windows does not ship"; exit 1
fi
if command -v wine >/dev/null; then
  W=$TMP/wine; mkdir -p "$W"
  # a clean environment: wine 9's loader aborts on some of a cloud shell's variables, and the
  # game must see Windows' own %APPDATA% (inside the prefix), not this machine's
  WINE=(env -i HOME="$W" PATH=/usr/bin:/bin WINEPREFIX="$W/prefix" WINEDEBUG=-all)
  timeout 300 "${WINE[@]}" wine "$EXE" --headless 900 > "$W/smoke.log" 2>&1 || true
  grep -E "SMOKE (OK|FAIL)" "$W/smoke.log" || { echo "no smoke verdict under wine:"; tail -20 "$W/smoke.log"; exit 1; }
  grep -q "SMOKE OK" "$W/smoke.log"
  # ...and with a window, as somebody will start it: until the curtain has gone up over the title.
  # (Wine's DirectX 12 cannot draw this and is what the library takes first here, so the first try
  # falls over, and src/ignition.rs has to find the other way in. That is half of what this is for.)
  if command -v Xvfb >/dev/null; then
    Xvfb -displayfd 3 -screen 0 1280x720x24 3>"$W/display" >/dev/null 2>&1 & X=$!
    for _ in $(seq 100); do [ -s "$W/display" ] && break; sleep 0.1; done
    WINE+=(DISPLAY=":$(cat "$W/display")" XDG_RUNTIME_DIR="$W")
    # (a desktop of wine's own: a virtual screen has no refresh rate, and winit insists on one)
    "${WINE[@]}" wine explorer /desktop=game,1280x720 "$(winpath "$EXE")" > "$W/window.log" 2>&1 & G=$!
    said() { cat "$W"/prefix/drive_c/users/*/AppData/Roaming/astrobonk/logs/session-*.log 2>/dev/null; }
    for _ in $(seq 60); do sleep 5; said | grep "^first picture" >/dev/null && break; done
    # (the name comes down letter by letter, and on a busy machine that takes minutes)
    for _ in $(seq 60); do said | grep "^title up" >/dev/null && break; sleep 5; done; sleep 5
    said | grep "^title up" >/dev/null || echo "  (the name had not come down yet when the picture was taken)"
    import -display ":$(cat "$W/display")" -window root "${OUT%.zip}-title.png" || true
    said | grep -E "^(graphics|drawn by|no picture|first picture|title up)" | sed 's/^/  /' || true
    "${WINE[@]}" wineserver -k >/dev/null 2>&1 || true
    kill $G $X 2>/dev/null || true
    said | grep "^first picture" >/dev/null || { echo "THE EXE NEVER SHOWED ITS TITLE"; said | tail -20; exit 1; }
    echo "WINDOW OK (${OUT%.zip}-title.png: look at it)"
  fi
else echo "wine not installed: exe NOT run"; fi
D=$TMP/ASTROBONK; mkdir -p "$D"
cp "$EXE" "$D/ASTROBONK.exe"
sed "s/@COMMIT@/$(git rev-parse --short HEAD)/" tools/dev/PLAYTEST.txt | sed 's/$/\r/' > "$D/READ ME FIRST.txt"
python3 - "$D" "$OUT" <<'PY'
import sys, os, zipfile
d, out = sys.argv[1:3]
with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
    for f in sorted(os.listdir(d)):
        z.write(os.path.join(d, f), "ASTROBONK/" + f)
PY
ls -la "$OUT"; echo "PACKED $(git rev-parse --short HEAD)"
