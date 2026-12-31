#!/bin/bash
# Builds Tom and packs it into a disk image to share: dist/Tom-<version>.dmg.
set -euo pipefail
cd "$(dirname "$0")"

./build-app.sh
./pack-image.sh
