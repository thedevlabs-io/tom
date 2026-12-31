#!/bin/bash
# Builds build/TOM.app. macOS ties the app's permissions to its signature, so it asks for them again after
# every build unless TOM_SIGN_IDENTITY names a signing certificate.
set -euo pipefail
cd "$(dirname "$0")/.."

app=build/TOM.app
swift build -c release --product TOM
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"

# Moved into place, because overwriting the file of a running app makes macOS kill it.
cp "$(swift build -c release --show-bin-path)/TOM" build/TOM.new
strip -x build/TOM.new
mv build/TOM.new "$app/Contents/MacOS/TOM"
cp Resources/Info.plist "$app/Contents/Info.plist"
cp Resources/TOM.icns Resources/logo.svg Resources/Fonts/*.ttf Models/silero_vad.onnx LICENSE THIRD_PARTY_NOTICES.md \
  "$app/Contents/Resources/"

# The hardened runtime keeps other programs from putting their code into TOM and using its permissions.
codesign --force --options runtime --entitlements Resources/TOM.entitlements --sign "${TOM_SIGN_IDENTITY:--}" "$app"
echo "Built $app"
