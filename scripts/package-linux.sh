#!/bin/bash
# Builds Tom in an old distribution, so that it also runs there, and packs it for all others. Needs Docker or Podman.
set -euo pipefail
cd "$(dirname "$0")/.."

containers=$(command -v docker || command -v podman)
# Made here, because Docker would make them for the administrator.
mkdir -p build target/linux
# The C library of AlmaLinux 8 is the oldest one that the engine of the bigger models works with.
"$containers" run --rm -v "$PWD:/tom" -w /tom -e CARGO_TARGET_DIR=target/linux \
  docker.io/library/almalinux:8@sha256:768bedc30fe0a536adb0a65d2eddb7caad364e514fbddd0ae9e026975f590342 bash -euc '
    dnf install -q -y gcc libxkbcommon-x11 python3.12 > /dev/null
    curl -fsSL https://sh.rustup.rs | sh -s -- -y -q --profile minimal --default-toolchain none
    . ~/.cargo/env
    scripts/build-linux.sh'
scripts/pack-linux.sh
