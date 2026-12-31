#!/bin/bash
# Downloads the voice detector into Models/. TOM itself downloads the languages.
set -euo pipefail
cd "$(dirname "$0")/.."

file=Models/silero_vad.onnx
source=https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models/silero_vad.onnx.gz
is_intact() {
  echo "f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31  $file" | shasum -a 256 --check --status 2>/dev/null
}

mkdir -p Models
if ! is_intact; then
  curl -fsSL "$source" | gunzip > "$file.part"
  mv "$file.part" "$file"
fi
if ! is_intact; then
  echo "$file doesn't match its checksum." >&2
  exit 1
fi
echo "The voice detector is ready"
