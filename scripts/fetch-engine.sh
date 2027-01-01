#!/bin/bash
# Gets the engine for the bigger models, as its makers have built it for Windows and Linux, and prints the folder that
# TRANSCRIBE_DIR has to name. On a Mac, Cargo builds the engine from its source instead.
# Usage: scripts/fetch-engine.sh linux-x86_64|linux-aarch64|windows-x86_64
set -euo pipefail
cd "$(dirname "$0")/.."

version=0.6.0
case ${1:-} in
  linux-x86_64) checksum=6c5825c73f98f7413c66450fabb31e9c3213434f9491356aa78e09ea8964da6d ;;
  linux-aarch64) checksum=22f68478b923c78cb3a9bd2e7a014dc3f978397db81cffc379d47c53299184f4 ;;
  windows-x86_64) checksum=d30604227513b5b6545544940806379b5d4e2349efd47265d4db6611cdab453f ;;
  *) grep '^# Usage' "$0" | cut -c3- >&2; exit 64 ;;
esac

folder=target/engine/$1
if [ ! -f "$folder/lib/transcribe-link.json" ]; then
  rm -rf "$folder"
  mkdir -p "$folder/lib" "$folder/bin" "$folder/include"
  curl -fsSL --retry 3 -o "$folder/engine.tar.gz" \
    "https://github.com/handy-computer/transcribe.cpp/releases/download/v$version/transcribe-native-$version-$1-cpu-vulkan.tar.gz"
  [[ $(sha256sum "$folder/engine.tar.gz") == "$checksum "* ]] || { echo "The engine doesn't match its checksum." >&2; exit 1; }
  tar -xzf "$folder/engine.tar.gz" -C "$folder/lib" --strip-components 1
  rm "$folder/engine.tar.gz"

  if [[ $1 == windows-* ]]; then
    # Windows links against a list of what a library offers, which isn't in the package.
    reader=$(find "$(rustc --print sysroot)" -name 'llvm-readobj*' | head -1)
    [ -n "$reader" ] || { echo "Run this first: rustup component add llvm-tools" >&2; exit 1; }
    tools=$(dirname "$reader")
    mv "$folder"/lib/*.dll "$folder/bin/"
    { echo LIBRARY transcribe.dll; echo EXPORTS; "$tools"/llvm-readobj --coff-exports "$folder/bin/transcribe.dll" | awk '$1 == "Name:" { print "  " $2 }'; } \
      | tr -d '\r' > "$folder/lib/transcribe.def"
    "$tools"/rust-lld -flavor link -lib -machine:x64 "-def:$folder/lib/transcribe.def" "-out:$folder/lib/transcribe.lib" >&2
  fi
  echo '{ "shared": true, "lib_dir": "lib", "include_dir": "include", "libraries": ["transcribe"] }' \
    > "$folder/lib/transcribe-link.json"
fi
echo "$PWD/$folder"
