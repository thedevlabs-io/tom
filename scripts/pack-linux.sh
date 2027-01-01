#!/bin/bash
# Packs build/linux and build/alpine for all distributions: a .deb, an .rpm, packages for Arch and Alpine Linux, an AppImage and
# a .tar.xz, in dist.
set -euo pipefail
cd "$(dirname "$0")/.."

# Usage: fetch <address> <SHA-256>. Keeps the file in build.
fetch() {
  local file=build/${1##*/}
  [ -f "$file" ] || curl -fsSL --retry 3 -o "$file" "$1"
  [[ $(sha256sum "$file") == "$2 "* ]] || { echo "$file doesn't match its checksum." >&2; exit 1; }
}

VERSION=$(scripts/version.sh)
machine=$(uname -m)
nfpm=2.49.2
runtime=20251108
case $machine in
  x86_64)
    ARCHITECTURE=amd64 nfpm_machine=x86_64
    nfpm_checksum=494554fc9105c0bcea5c5e8e6cb9b4ac155ff5b22f27501c9e9e8d8803ca1c15
    runtime_checksum=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
    ;;
  aarch64)
    ARCHITECTURE=arm64 nfpm_machine=arm64
    nfpm_checksum=c8fbda66464c76d0dff238ac6edbca5d818c14b333a10611f7dd9a492b7cefde
    runtime_checksum=00cbdfcf917cc6c0ff6d3347d59e0ca1f7f45a6df1a428a0d6d8a78664d87444
    ;;
esac
export VERSION ARCHITECTURE
name=Tom-$VERSION-linux-$machine
mkdir -p dist

tar -cJf "dist/$name.tar.xz" --owner=0 --group=0 --transform "s,^linux,$name," -C build linux

fetch "https://github.com/goreleaser/nfpm/releases/download/v$nfpm/nfpm_${nfpm}_Linux_$nfpm_machine.tar.gz" $nfpm_checksum
tar -xzf "build/nfpm_${nfpm}_Linux_$nfpm_machine.tar.gz" -C build nfpm
# Usage: package <kind> <ending of the file> <folder>
package() {
  FOLDER=$3 build/nfpm package --config Resources/Linux/packages.yaml --packager "$1" --target "dist/$name.$2"
}
package deb deb build/linux
package rpm rpm build/linux
package archlinux pkg.tar.zst build/linux
package apk apk build/alpine

# An AppImage is a small program that mounts the folder after it.
fetch "https://github.com/AppImage/type2-runtime/releases/download/$runtime/runtime-$machine" $runtime_checksum
rm -rf build/image
mkdir build/image
cp -r build/linux build/image/usr
ln -s usr/bin/tom build/image/AppRun
cp Resources/Linux/io.thedevlabs.tom.desktop build/image/
cp Resources/Tom.png build/image/io.thedevlabs.tom.png
ln -s io.thedevlabs.tom.png build/image/.DirIcon
mksquashfs build/image build/image.squashfs -noappend -quiet -no-progress -all-root -comp zstd -Xcompression-level 22
cat "build/runtime-$machine" build/image.squashfs > "dist/$name.AppImage"
chmod +x "dist/$name.AppImage"
ls -l dist
