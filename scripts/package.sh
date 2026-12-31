#!/bin/bash
# Packs build/TOM.app into a disk image to share: dist/TOM-<version>.dmg.
set -euo pipefail
cd "$(dirname "$0")/.."

scripts/build-app.sh
version=$(plutil -extract CFBundleShortVersionString raw Resources/Info.plist)
image=dist/TOM-$version.dmg
folder=$(mktemp -d build/image.XXXXXX)

cp -Rc build/TOM.app "$folder/"
ln -s /Applications "$folder/Applications"
cp "Resources/How to open TOM.txt" "$folder/"
mkdir -p dist
hdiutil create -quiet -ov -volname "TOM $version" -srcfolder "$folder" -fs HFS+ -format ULMO "$image"
hdiutil verify -quiet "$image"
echo "Packed $image ($(du -h "$image" | cut -f1 | tr -d ' ')), SHA-256 $(shasum -a 256 "$image" | cut -d' ' -f1)"
