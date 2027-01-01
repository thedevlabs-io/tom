#!/bin/bash
# Builds build/linux, with everything that belongs into /usr. Tom then runs wherever the C library is at least as new as on
# the computer that builds it.
set -euo pipefail
cd "$(dirname "$0")/.."

architecture=$(uname -m)
TRANSCRIBE_DIR=$(scripts/fetch-engine.sh "linux-$architecture")
export TRANSCRIBE_DIR
cargo build --locked --profile dist -p tom -p tom-engine

rm -rf build/linux
mkdir -p build/linux/{bin,lib/tom/keyboard,share/{applications,doc/tom,metainfo,icons/hicolor/{256x256,scalable}/apps}}
programs=${CARGO_TARGET_DIR:-target}/dist
cp "$programs/tom" build/linux/bin/
cp "$programs/tom-engine" "$TRANSCRIBE_DIR"/lib/*.so Models/silero_vad.onnx Models/silero-vad-v6.2-F32.gguf build/linux/lib/tom/

# Tom's window needs these, and not every desktop has them.
for library in libxkbcommon.so.0 libxkbcommon-x11.so.0 libxcb-xkb.so.1; do
  cp "$(/sbin/ldconfig -p | awk -v name=$library '$1 == name { print $NF; exit }')" build/linux/lib/tom/keyboard/
done

id=io.thedevlabs.tom
cp Resources/Linux/$id.desktop build/linux/share/applications/
cp Resources/Linux/$id.metainfo.xml build/linux/share/metainfo/
cp Resources/Tom.png build/linux/share/icons/hicolor/256x256/apps/$id.png
cp Resources/logo.svg build/linux/share/icons/hicolor/scalable/apps/$id.svg
cp LICENSE THIRD_PARTY_NOTICES.md build/linux/share/doc/tom/
scripts/crate-licenses.py > build/linux/share/doc/tom/RUST_CRATES.txt
echo "Built build/linux"
