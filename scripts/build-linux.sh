#!/bin/bash
# Builds build/linux, or build/alpine on Alpine Linux, with everything that belongs into /usr. Tom then runs wherever the C
# library is at least as new as on the computer that builds it.
set -euo pipefail
cd "$(dirname "$0")/.."

programs=${CARGO_TARGET_DIR:-target}/dist
if [ -f /etc/alpine-release ]; then
  folder=build/alpine
  # The window opens the libraries of the desktop while it runs, and only a dynamic program can do that.
  RUSTFLAGS="-C target-feature=-crt-static" cargo build --locked --profile dist -p tom
else
  folder=build/linux
  TRANSCRIBE_DIR=$(scripts/fetch-engine.sh "linux-$(uname -m)")
  export TRANSCRIBE_DIR
  cargo build --locked --profile dist -p tom -p tom-engine
fi

rm -rf "$folder"
mkdir -p "$folder"/{bin,lib/tom,share/{applications,doc/tom,metainfo,icons/hicolor/{256x256,scalable}/apps}}
cp "$programs/tom" "$folder/bin/"
cp Models/silero_vad.onnx "$folder/lib/tom/"

id=io.thedevlabs.tom
cp Resources/Linux/$id.desktop "$folder/share/applications/"
cp Resources/Linux/$id.metainfo.xml "$folder/share/metainfo/"
cp Resources/Tom.png "$folder/share/icons/hicolor/256x256/apps/$id.png"
cp Resources/logo.svg "$folder/share/icons/hicolor/scalable/apps/$id.svg"
cp LICENSE THIRD_PARTY_NOTICES.md "$folder/share/doc/tom/"
scripts/crate-licenses.py > "$folder/share/doc/tom/RUST_CRATES.txt"

if [ -n "${TRANSCRIBE_DIR:-}" ]; then
  cp "$programs/tom-engine" "$TRANSCRIBE_DIR"/lib/*.so Models/silero-vad-v6.2-F32.gguf "$folder/lib/tom/"
  # The window needs these to read the keyboard, and not every desktop has them.
  mkdir "$folder/lib/tom/keyboard"
  for library in libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1; do
    cp "$(/sbin/ldconfig -p | awk -v name=$library '$1 == name { print $NF; exit }')" "$folder/lib/tom/keyboard/"
  done
fi
echo "Built $folder"
