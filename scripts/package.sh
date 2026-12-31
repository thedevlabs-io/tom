#!/bin/bash
# Packs build/Tom.app into a disk image to share: dist/Tom-<version>.dmg.
set -euo pipefail
cd "$(dirname "$0")/.."

scripts/build-app.sh
version=$(plutil -extract CFBundleShortVersionString raw Resources/Info.plist)
image=dist/Tom-$version.dmg
folder=$(mktemp -d build/image.XXXXXX)
trap 'rm -r "$folder"' EXIT

cp -Rc build/Tom.app "$folder/"
ln -s /Applications "$folder/Applications"
cp "Resources/How to open Tom.txt" "$folder/"
mkdir -p dist
hdiutil create -quiet -ov -volname "Tom $version" -srcfolder "$folder" -fs HFS+ -format ULMO "$image"
hdiutil verify -quiet "$image"
echo "Packed $image ($(du -h "$image" | cut -f1 | tr -d ' ')), SHA-256 $(shasum -a 256 "$image" | cut -d' ' -f1)"
