#!/bin/bash
# One-time system setup for a Linux cloud container (Ubuntu): the libraries Bevy links against,
# plus a virtual display and a software Vulkan driver so the WINDOWED game can run headlessly
# for screenshots and two-instance co-op tests. Safe to re-run.
set -e
export DEBIAN_FRONTEND=noninteractive
apt-get update -qq
apt-get install -y -qq pkg-config libwayland-dev libasound2-dev libudev-dev libxkbcommon-dev \
  libxkbcommon-x11-0 libxcursor1 libxrandr2 libxi6 xvfb mesa-vulkan-drivers libvulkan1 \
  libgl1-mesa-dri libegl1 x11-utils xdotool imagemagick binutils >/dev/null
# WINDOWS=1 also installs what windows.sh needs to cross-compile and test a Windows build
if [ "$WINDOWS" = 1 ]; then
  apt-get install -y -qq --no-install-recommends mingw-w64 wine64 wine >/dev/null
  rustup target add x86_64-pc-windows-gnu
fi
# SOUND=1: sound cards that exist on paper only, for headphones.sh
if [ "$SOUND" = 1 ]; then
  apt-get install -y -qq --no-install-recommends pulseaudio pulseaudio-utils libasound2-plugins >/dev/null
fi
echo "setup done"
