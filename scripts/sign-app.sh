#!/bin/bash
# Signs build/Tom.app. macOS ties the app's permissions to its signature. With TOM_SIGN_IDENTITY, the name of a signing
# certificate, they stay when Tom is updated. Without it, macOS asks for them again after every build.
set -euo pipefail
cd "$(dirname "$0")/.."

# The hardened runtime keeps other programs from putting their code into Tom and using its permissions.
codesign --force --options runtime --entitlements Resources/Tom.entitlements --sign "${TOM_SIGN_IDENTITY:--}" build/Tom.app
codesign --verify --strict build/Tom.app
echo "Signed build/Tom.app"
