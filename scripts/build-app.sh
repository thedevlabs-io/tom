#!/bin/bash
# Builds build/Tom.app.
set -euo pipefail
cd "$(dirname "$0")/.."

app=build/Tom.app
MACOSX_DEPLOYMENT_TARGET=$(plutil -extract LSMinimumSystemVersion raw Resources/Info.plist)
export MACOSX_DEPLOYMENT_TARGET
cargo build --locked --profile dist -p tom -p tom-engine
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"

# Moved into place, because overwriting the file of a running app makes macOS kill it.
programs=${CARGO_TARGET_DIR:-target}/dist
for program in tom:Tom tom-engine:tom-engine; do
  cp "$programs/${program%:*}" build/program.new
  mv build/program.new "$app/Contents/MacOS/${program#*:}"
done
cp Resources/Tom.icns Models/silero_vad.onnx Models/silero-vad-v6.2-F32.gguf LICENSE THIRD_PARTY_NOTICES.md "$app/Contents/Resources/"
scripts/crate-licenses.py > "$app/Contents/Resources/RUST_CRATES.txt"

# macOS only compares the second number, which has to grow with every version.
version=$(scripts/version.sh)
IFS=. read -r major minor patch <<< "$version"
plutil -replace CFBundleShortVersionString -string "$version" -o "$app/Contents/Info.plist" Resources/Info.plist
plutil -replace CFBundleVersion -string $((major * 10000 + minor * 100 + patch)) "$app/Contents/Info.plist"

scripts/sign-app.sh
