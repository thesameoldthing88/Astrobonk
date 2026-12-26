#!/bin/bash
# Every staged headless test there is, two at a time (the smoke matrix is `smoke.sh`): one line each,
# what the game said about it and the flags it was run with. About twenty minutes with a normal build
# (ONLY="--boss": every boss from one end to the other, alone, and the last fights of five of them with two).
# Usage: probes.sh [outdir]     BIN=<binary>  JOBS=2  ONLY="--guests" (only the tests with that in them)
BIN=$(readlink -f "${BIN:-./.astrobonk-bin}"); O=${1:-$(mktemp -d /tmp/astrobonk-probes-XXXX)}
mkdir -p "$O" || exit 2
LIST='2400 --weapons
3600 --techs
3000 --bestiary
3000 --tomes
2400 --items
2400 --suits
2400 --coop2 --deathsave
2400 --coop2 --assist
2400 --overflow
2400 --daynight
2400 --hazards
2400 --hazards --planet darkmoon
2400 --coop2 --guests
2400 --coop2 --revive
2400 --coop2 --cascade
2400 --coop2 --duos
2400 --coop2 --dropin
2400 --coop2 --comet-peer
2400 --coop2 --storm-peer --planet mars
2400 --choices
1200 --minibossnow
1800 --staticnow
2400 --coop4
2400 --enemydist
4500 --boss jr
4500 --boss rover
4500 --boss worm
4500 --boss welcome
4500 --boss drill
4500 --boss judge
4500 --boss phone
4500 --boss ballerina
6000 --boss cosmonaut
4500 --boss worm --phase 3 --coop2
4500 --boss judge --phase 3 --coop2
4500 --boss drill --phase 2 --coop2
4500 --boss phone --coop2
4500 --boss cosmonaut --phase 3 --coop2'
one() { # number, then the arguments
  n=$1; shift
  APPDATA=$(mktemp -d) nice -n 5 timeout 900 "$BIN" --headless "$@" > "$O/$n.txt" 2>&1; rc=$?
  said=$(grep -aoE "SMOKE (OK|FAIL).*|panicked at.*" "$O/$n.txt" | head -2 | tr "\n" " " | cut -c1-200)
  if [ $rc = 0 ] && [ "${said#SMOKE OK}" != "$said" ]; then echo "ok    [$*]"; else echo "FAIL  [$*] rc $rc: ${said:-said nothing} ($O/$n.txt)"; fi
}
export -f one; export BIN O
R=$(echo "$LIST" | grep -F -- "${ONLY:-}" | nl -ba | xargs -P "${JOBS:-2}" -d '\n' -I{} bash -c 'set -- {}; one "$@"')
echo "$R"; bad=$(echo "$R" | grep -c "^FAIL"); echo "$(echo "$R" | grep -c "^ok") ok, $bad failed"; [ "$bad" = 0 ]
