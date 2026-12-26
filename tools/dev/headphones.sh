#!/bin/bash
# Is the real game heard, and what becomes of its sound when he puts his headphones on and pulls
# them out again? (src/loudspeaker.rs.) Two sound cards that exist on paper only, PulseAudio's, and
# what each of them plays is written down.
# Usage: headphones.sh <prefix>          BIN=another binary; PART=secs per part (40)
#        EXE=path/to/ASTROBONK.exe headphones.sh <prefix>     the Windows build, under Wine
# Linux:   laptop - no card at all - laptop again. (Its default card is always called "default".)
# Windows: laptop - headphones on - headphones pulled out. Needs: SOUND=1 tools/dev/setup.sh
PFX=$1; PART=${PART:-40}; [ -n "$PFX" ] || { echo "headphones.sh <prefix>"; exit 2; }
mkdir -p "$(dirname "$PFX")"; W=$(mktemp -d /tmp/astrobonk-ears-XXXX); chmod 700 "$W"
export PULSE_RUNTIME_PATH=$W/run PULSE_STATE_PATH=$W/state PULSE_COOKIE=$W/cookie PULSE_SERVER=unix:$W/sock
PIDS=()
card() {   # the two cards, or whatever is left of them
  pulseaudio -n --daemonize=no --exit-idle-time=-1 --disallow-exit=yes \
    -L "module-null-sink sink_name=laptop rate=48000 sink_properties=device.description=laptop" \
    -L "module-null-sink sink_name=phones rate=44100 sink_properties=device.description=phones" \
    -L "module-native-protocol-unix socket=$W/sock auth-anonymous=1" > "$W/pulse.log" 2>&1 & PULSE=$!
  for _ in $(seq 50); do pactl info >/dev/null 2>&1 && break; sleep 0.2; done
  pactl set-default-sink laptop || { echo "HEADPHONES FAIL: no paper card"; cat "$W/pulse.log"; exit 1; }
}
bye() { kill "${PIDS[@]}" 2>/dev/null; [ -n "$EXE" ] && env -i HOME="$W/home" WINEPREFIX="$W/prefix" PATH="$PATH" wineserver -k 2>/dev/null; kill $PULSE 2>/dev/null; }
trap bye EXIT
hear() { timeout "$PART" parec -d "$1.monitor" --format=s16le --rate=44100 --channels=2 > "$PFX-$2-$1.raw"; }
card
DF=$W/display; Xvfb -displayfd 3 -screen 0 640x360x24 3>"$DF" >/dev/null 2>&1 & PIDS+=($!)
for _ in $(seq 50); do [ -s "$DF" ] && break; sleep 0.1; done; export DISPLAY=:$(cat "$DF")
if [ -n "$EXE" ]; then
  mkdir -p "$W/home"
  WINE=(env -i HOME="$W/home" WINEPREFIX="$W/prefix" WINEDEBUG=-all WINEDLLOVERRIDES="mscoree,mshtml=" PATH="$PATH" DISPLAY="$DISPLAY" PULSE_SERVER="$PULSE_SERVER" PULSE_COOKIE="$PULSE_COOKIE" XDG_RUNTIME_DIR="$W")
  "${WINE[@]}" wineboot -i >/dev/null 2>&1
  "${WINE[@]}" wine explorer /desktop=game,640x360 "Z:$(realpath "$EXE" | tr / '\\')" > "$PFX.log" 2>&1 & PIDS+=($!)
  said() { cat "$W"/prefix/drive_c/users/*/AppData/Roaming/astrobonk/logs/session-*.log 2>/dev/null; }
else
  export APPDATA=$W/appdata; mkdir -p "$APPDATA"
  "${BIN:-./.astrobonk-bin}" --window 640x360 --dev --visit title/9999 > "$PFX.log" 2>&1 & PIDS+=($!)
  said() { cat "$APPDATA"/astrobonk/logs/session-*.log 2>/dev/null; }
fi
for _ in $(seq 240); do said | grep -q "^SOUND all recorded" && break; sleep 5; done
hear laptop 1
if [ -n "$EXE" ]; then
  # (Wine reads which card is meant from here every time it is asked)
  KEY='HKLM\Software\Microsoft\Windows\CurrentVersion\MMDevices\Audio\Render'
  id() { "${WINE[@]}" wine reg query "$KEY" /s 2>/dev/null | tr -d '\r' | awk -v n="$1" '/^HKEY/{k=$0} $0 ~ n {print k}' | grep -oE '\{[0-9A-Fa-f-]{36}\}' | head -1; }
  "${WINE[@]}" wine reg add 'HKCU\Software\Wine\Drivers\winepulse.drv' /v DefaultOutput /d "{0.0.0.00000000}.$(id phones)" /f >/dev/null 2>&1
  sleep 5; hear phones 2 & hear laptop 2; wait $!
  pactl list short modules | awk '/sink_name=phones/{print $1}' | xargs -r pactl unload-module
  sleep 6; hear laptop 3
else
  kill $PULSE; wait $PULSE 2>/dev/null; sleep 15; card; sleep 40; hear laptop 3
fi
said | grep -a "^SOUND\|PANIC\|MISHAP" | sed 's/^/  /'
said > "$PFX.session.log"
python3 - "$PFX" "$EXE" <<'PY'
import glob, sys
import numpy as np
pfx, exe = sys.argv[1:3]
bad = 0
want = {"1-laptop": True, "2-phones": True, "2-laptop": False, "3-laptop": True} if exe else {"1-laptop": True, "3-laptop": True}
for part, loud in want.items():
    x = np.fromfile(f"{pfx}-{part}.raw", np.int16).astype(np.float64) / 32768
    x = x[: len(x) // 2 * 2].reshape(-1, 2)
    level = 20 * np.log10(np.sqrt((x ** 2).mean()) + 1e-9) if len(x) else -180.0
    ok = (level > -60) == loud and len(x) > 44100
    bad += not ok
    print(f"  part {part}: {len(x)/44100:.0f} s at {level:.0f} dB, {'as it should be' if ok else 'and it should be ' + ('heard' if loud else 'silent')}")
print("HEADPHONES FAIL" if bad else "HEADPHONES OK")
sys.exit(bad > 0)
PY
