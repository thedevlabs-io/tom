#!/bin/bash
# Builds Tom in an old distribution, so that it also runs there, and in Alpine Linux, which has another C library. Then it
# packs Tom for all of them. Needs Docker or Podman.
set -euo pipefail
cd "$(dirname "$0")/.."

containers=$(command -v docker || command -v podman)
build_in() {
  "$containers" run --rm -v "$PWD:/tom" -w /tom -e "CARGO_TARGET_DIR=target/$1" "docker.io/library/$2" sh -euc "$3; scripts/build-linux.sh"
}

scripts/fetch-models.sh
# Made here, because Docker would make them for the administrator.
mkdir -p build target/almalinux target/alpine
# The engine of the bigger models needs a C library that is at least as new as this one.
build_in almalinux almalinux:8@sha256:768bedc30fe0a536adb0a65d2eddb7caad364e514fbddd0ae9e026975f590342 '
  dnf install -q -y gcc libxkbcommon-x11 python3.12 > /dev/null
  curl -fsSL https://sh.rustup.rs | sh -s -- -y -q --profile minimal --default-toolchain none
  . ~/.cargo/env'
build_in alpine rust:1.101.0-alpine@sha256:8d4d01b8a90fa378730b35ca7a07c6dae02c95a3b4ca5e4905807206f26ae997 'apk add -q bash gcc musl-dev python3'
scripts/pack-linux.sh
