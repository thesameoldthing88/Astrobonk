#!/bin/bash
# Cross-compile the checkout in the CURRENT DIRECTORY for Windows (x86_64) and pack it as a zip
# somebody can double-click. Needs setup.sh to have been run with WINDOWS=1 (mingw-w64, wine
# and the rust target). Usage: windows.sh <out.zip>
# Proves the exe before packing it: the headless smoke has to pass under wine, and the exe may
# import nothing but DLLs every Windows has.
set -e
OUT=${1:?usage: windows.sh <out.zip>}
MAIN=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$MAIN/target}
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
T=x86_64-pc-windows-gnu
nice -n 5 cargo build --profile playtest --target $T --message-format=short 2>&1 | grep -vE "^\s+(Compiling|Downloaded|Downloading)|warning: " | tail -n 40
EXE=$CARGO_TARGET_DIR/$T/playtest/astrobonk.exe
[ -f "$EXE" ] || { echo "no exe built"; exit 1; }
echo "imports: $(x86_64-w64-mingw32-objdump -p "$EXE" | sed -n 's/.*DLL Name: //p' | sort -fu | tr '\n' ' ')"
if x86_64-w64-mingw32-objdump -p "$EXE" | grep -iE "DLL Name: (libgcc|libstdc|libwinpthread)"; then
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
ls -la "$OUT"
