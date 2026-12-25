#!/bin/bash
# Cross-compile the checkout in the CURRENT DIRECTORY for Windows (x86_64) and pack it as a zip
# somebody can double-click. Needs setup.sh to have been run with WINDOWS=1 (mingw-w64, wine
# and the rust target). Usage: windows.sh <out.zip>
#                              windows.sh --check     (only: does it compile? about a minute)
# Nobody but Windows ever compiles what stands under #[cfg(windows)], so run --check after touching it.
# Proves the exe before packing it: it is from this build and no older one, it has its icon and opens no
# console, it imports nothing but DLLs every Windows has, and the headless smoke passes under wine.
set -e -o pipefail
OUT=${1:?usage: windows.sh <out.zip> | --check}
MAIN=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$MAIN/target}
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
T=x86_64-pc-windows-gnu
LOG=$(mktemp)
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
HEAD=$(mktemp); PARTS=$(mktemp)
x86_64-w64-mingw32-objdump -p "$EXE" > "$HEAD"; x86_64-w64-mingw32-objdump -h "$EXE" > "$PARTS"
grep -q "\.rsrc" "$PARTS" || { echo "the exe has no icon (build.rs, .rsrc)"; exit 1; }
grep -q "^Subsystem.*Windows GUI" "$HEAD" || { echo "the exe would open a console window"; exit 1; }
echo "imports: $(sed -n 's/.*DLL Name: //p' "$HEAD" | sort -fu | tr '\n' ' ')"
if grep -iE "DLL Name: (libgcc|libstdc|libwinpthread)" "$HEAD"; then
  echo "exe needs a mingw runtime DLL Windows does not ship"; exit 1
fi
if command -v wine >/dev/null; then
  W=$(mktemp -d)
  # a clean environment: wine 9's loader aborts on some of a cloud shell's variables, and the
  # game must see Windows' own %APPDATA% (inside the prefix), not this machine's
  WINE=(env -i HOME="$W" PATH=/usr/bin:/bin WINEPREFIX="$W/prefix" WINEDEBUG=-all)
  timeout 300 "${WINE[@]}" wine "$EXE" --headless 900 > "$W/smoke.log" 2>&1 || true
  grep -E "SMOKE (OK|FAIL)" "$W/smoke.log" || { echo "no smoke verdict under wine:"; tail -20 "$W/smoke.log"; exit 1; }
  grep -q "SMOKE OK" "$W/smoke.log"
else echo "wine not installed: exe NOT run"; fi
D=$(mktemp -d)/ASTROBONK; mkdir -p "$D"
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
