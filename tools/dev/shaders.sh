#!/bin/bash
# shaders.sh [outdir]: would Microsoft's old shader compiler take every shader of this checkout?
# A Windows machine without a Vulkan driver draws by DirectX 12, and there that compiler (FXC) turns our
# WGSL into its own. It is stricter than Vulkan's, nobody here has Windows, and a shader it refuses is a
# crowd nobody can see. So the game writes down every shader it has had built (src/dump.rs, a build of its
# own: --features dump-shaders), and tools/shaders translates them as wgpu does and asks the real thing,
# under Wine. Run it before a Windows build when a shader or a material has changed.
#   WORLDS="moon mars"  which worlds it goes to besides the title (default: all that have a fight)
#   AT=75               how many seconds into each it writes them down (more on a busy machine)
#   BIN=<path>          a build with the feature that is there already
# Needs setup.sh with WINDOWS=1. The compiler itself (4 MB) is fetched once, from Mozilla's fxc2.
set -o pipefail
OUT=$(realpath -m "${1:-/tmp/astrobonk-shaders}"); mkdir -p "$OUT"
HERE=$(cd "$(dirname "$0")" && pwd)
DEN=${XDG_CACHE_HOME:-$HOME/.cache}/astrobonk-fxc; mkdir -p "$DEN/bin" "$DEN/home"
DLL=$DEN/bin/d3dcompiler_47.dll
right() { echo "4432bbd1a390874f3f0a503d45cc48d346abc3a8c0213c289f4b615bf0ee84f3  $DLL" | sha256sum -c --status 2>/dev/null; }
right || curl -fsSL -o "$DLL" https://raw.githubusercontent.com/mozilla/fxc2/master/dll/d3dcompiler_47.dll
right || { echo "SHADERS FAIL: could not fetch the compiler"; rm -f "$DLL"; exit 1; }
CARGO_TARGET_DIR=$DEN/target cargo build -q --release --target x86_64-pc-windows-gnu --manifest-path "$HERE/../shaders/Cargo.toml" || { echo "SHADERS FAIL: tools/shaders does not build"; exit 1; }
cp "$DEN/target/x86_64-pc-windows-gnu/release/shaders.exe" "$DEN/bin/"
if [ -z "$BIN" ]; then
  QUICK=1 FEATURES=dump-shaders AS="$OUT/astrobonk" "$HERE/build.sh" | tail -n 5
  BIN=$OUT/astrobonk
fi
[ -x "$BIN" ] || { echo "SHADERS FAIL: no build"; exit 1; }
DIRS=()
write_down() { # <name> [game args...]
  local n=$1; shift
  rm -rf "${OUT:?}/$n"
  APPDATA=$(mktemp -d /tmp/astrobonk-shaders-XXXX) BIN=$BIN EVERY=15 "$HERE/win.sh" 600 "$OUT/$n" --dev --dump-shaders "$OUT/$n" --dump-at "${AT:-75}" "$@" > "$OUT/$n.txt" 2>&1
  grep -o "DUMPED.*" "$OUT/$n.log" || { echo "SHADERS FAIL: nothing written by $n (see $OUT/$n.log)"; exit 1; }
  DIRS+=("Z:$(echo "$OUT/$n" | tr / '\\')")
}
write_down title
# (what is left of a run on a machine that can do little, and that has to paint fewer pixels)
WGPU_SETTINGS_PRIO=compatibility write_down weak --picture 0.6 --autodrop --botinput --autopick
for w in ${WORLDS:-moon mars darkmoon}; do write_down "$w" --autodrop --botinput --autopick --planet "$w" --bossnow; done
# a shader of ours that nobody has had built has not been asked about
missed=0
for f in $(cd "$HERE/../../src" && grep -l "^@vertex\|^@fragment\|^@compute" *.wgsl */*.wgsl */*/*.wgsl); do
  as=_$f; [ "$f" = "${f#*/}" ] || as=${f##*/}
  ls "$OUT"/*/[0-9][0-9][0-9]_"${as%.wgsl}"_wgsl_.wgsl > /dev/null 2>&1 || { echo "NOT ASKED ABOUT: src/$f was drawn nowhere"; missed=1; }
done
WINE=(env -i PATH=/usr/bin:/bin HOME="$DEN/home" WINEPREFIX="$DEN/home/prefix" WINEDEBUG=-all WINEDLLOVERRIDES="d3dcompiler_47=n;mscoree,mshtml=")
[ -d "$DEN/home/prefix" ] || "${WINE[@]}" wineboot -i > /dev/null 2>&1
(cd "$DEN/bin" && "${WINE[@]}" wine shaders.exe "${DIRS[@]}" 2>/dev/null) | tr -d '\r' | tee "$OUT/verdict.txt" | grep -v "^ok"; rc=${PIPESTATUS[0]}
"${WINE[@]}" wineserver -w
grep -q "^SHADERS" "$OUT/verdict.txt" || { echo "SHADERS FAIL: it stopped in the middle (see $OUT/verdict.txt)"; exit 1; }
[ $missed = 0 ] || exit 1
exit $rc
