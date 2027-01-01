#!/bin/bash
# Signs build/Tom.app. macOS ties the app's permissions to its signature. With TOM_SIGN_IDENTITY, the name of a signing
# certificate, they stay when Tom is updated. Without it, macOS asks for them again after every build.
set -euo pipefail
cd "$(dirname "$0")/.."

# The hardened runtime keeps other programs from putting their code into Tom and using its permissions. The engine for the
# bigger models never uses the microphone itself.
sign() {
  codesign --force --options runtime --sign "${TOM_SIGN_IDENTITY:--}" "$@"
}
sign --identifier io.thedevlabs.tom.engine build/Tom.app/Contents/MacOS/tom-engine
sign --entitlements Resources/Tom.entitlements build/Tom.app
codesign --verify --strict --deep build/Tom.app
echo "Signed build/Tom.app"
