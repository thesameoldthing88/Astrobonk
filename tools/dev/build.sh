#!/bin/bash
# Build the checkout in the CURRENT DIRECTORY and put a debug-stripped binary at ./.astrobonk-bin.
# All worktrees share one target dir (the main checkout's), so dependencies compile once. A
# worktree that will be rebuilt a lot is better off with its own: hard-link one with
#   cp -al <main>/target/. <worktree>-target   and export CARGO_TARGET_DIR=<worktree>-target
# (deps are reused, and its incremental cache survives other worktrees' builds). A lock
# makes "build + copy" atomic across parallel worktrees. The root crate's fingerprint is stored
# RELATIVE to the package root and cannot tell two worktrees apart, so when the previous build
# came from a different directory we delete that fingerprint and force a recompile from THIS
# checkout. Errors print in short form; warnings are counted (pass -v to list them).
MAIN=$(cd "$(git rev-parse --git-common-dir)/.." && pwd)
export CARGO_TARGET_DIR=${CARGO_TARGET_DIR:-$MAIN/target}
mkdir -p "$CARGO_TARGET_DIR"
exec 9>"$CARGO_TARGET_DIR/.astrobonk-build.lock"
flock 9
LASTF=$CARGO_TARGET_DIR/.astrobonk-last-src
if [ "$(cat "$LASTF" 2>/dev/null)" != "$PWD" ]; then rm -rf "$CARGO_TARGET_DIR"/debug/.fingerprint/astrobonk-*; fi
LOG=$(mktemp)
# QUICK=1: our own crate unoptimised, for looking at art and layout. (The horde simulates several
# times slower; use a normal build for the smoke and for feel.)
# Either way without debug info, which would only be stripped again (a panic says its file and line
# without it), and without the optimiser's second round over our own 256 pieces ("thin local LTO",
# which rustc adds by itself to anything optimised): that round costs as much as all the rest (a
# build from nothing takes ten minutes of processor time without it, twenty with it). The options go
# to our crate alone, so nothing of Bevy is built anew for them.
# FEATURES=name builds with that feature of Cargo.toml, AS=path puts the binary there instead.
AS=${AS:-./.astrobonk-bin}
FLAGS=(--config 'profile.dev.package.astrobonk.debug=false'); [ -n "$QUICK" ] && FLAGS+=(--config 'profile.dev.package.astrobonk.opt-level=0')
[ -n "$FEATURES" ] && FLAGS+=(--features "$FEATURES")
cargo rustc "${FLAGS[@]}" --message-format=short -- -Clto=off -Cstrip=debuginfo > "$LOG" 2>&1
rc=$?
echo "$PWD" > "$LASTF"
if [ "$1" = "-v" ]; then grep -vE "^\s+(Compiling|Checking|Downloaded|Downloading)" "$LOG" | tail -n 150
else grep -vE "^\s+(Compiling|Checking|Downloaded|Downloading)" "$LOG" | grep -v ": warning: " | tail -n 100; fi
echo "(warnings: $(grep -c ': warning: ' "$LOG"))"
grep -q "wayland-client\|alsa\|libudev" "$LOG" && [ "$rc" != 0 ] && echo "HINT: system libraries missing — run tools/dev/setup.sh"
rm -f "$LOG"
if [ "$rc" = "0" ]; then cp "$CARGO_TARGET_DIR/debug/astrobonk" "$AS.tmp" && mv -f "$AS.tmp" "$AS"
  # Cargo's own copy (and its hard link in deps/) nobody runs, and five worktrees with one each fill
  # the disk: out it goes. Asked again, cargo links it again, in a minute.
  rm -f "$CARGO_TARGET_DIR/debug/astrobonk" $(ls "$CARGO_TARGET_DIR"/debug/deps/astrobonk-???????????????? 2>/dev/null | grep -v '\.')
  echo "BUILD OK -> $AS (built from $PWD; debug info stripped; panics still report file:line)"
else echo "BUILD FAILED (rc=$rc)"; fi
exit $rc
