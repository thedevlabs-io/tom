#!/bin/bash
# Builds build/Tom.app.
set -euo pipefail
cd "$(dirname "$0")/.."

app=build/Tom.app
swift build -c release --product Tom
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"

# Moved into place, because overwriting the file of a running app makes macOS kill it.
cp "$(swift build -c release --show-bin-path)/Tom" build/Tom.new
strip -x build/Tom.new
mv build/Tom.new "$app/Contents/MacOS/Tom"
cp Resources/Info.plist "$app/Contents/Info.plist"
cp Resources/Tom.icns Resources/*.svg Resources/Fonts/*.ttf Models/silero_vad.onnx Models/silero-vad-v6.2-F32.gguf LICENSE THIRD_PARTY_NOTICES.md \
  "$app/Contents/Resources/"

scripts/sign-app.sh
