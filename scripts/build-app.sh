#!/bin/bash
# Builds build/Tom.app. macOS ties the app's permissions to its signature, so it asks for them again after
# every build unless TOM_SIGN_IDENTITY names a signing certificate.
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
cp Resources/Tom.icns Resources/logo.svg Resources/Fonts/*.ttf Models/silero_vad.onnx LICENSE THIRD_PARTY_NOTICES.md \
  "$app/Contents/Resources/"

# The hardened runtime keeps other programs from putting their code into Tom and using its permissions.
codesign --force --options runtime --entitlements Resources/Tom.entitlements --sign "${TOM_SIGN_IDENTITY:--}" "$app"
echo "Built $app"
