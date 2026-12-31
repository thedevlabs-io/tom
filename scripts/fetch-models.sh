#!/bin/bash
# Downloads the voice detectors of both engines into Models/. Tom itself downloads the models that understand speech.
set -euo pipefail
cd "$(dirname "$0")/.."

is_intact() {
  shasum -a 256 --check --status 2>/dev/null <<< "$2  $1"
}

# Usage: fetch <file> <its SHA-256> <address>. Unpacks what ends in .gz.
fetch() {
  is_intact "$1" "$2" && return
  curl -fsSL --retry 3 "$3" | if [[ $3 == *.gz ]]; then gunzip; else cat; fi > "$1.part"
  mv "$1.part" "$1"
  is_intact "$1" "$2" || { echo "$1 doesn't match its checksum." >&2; exit 1; }
}

mkdir -p Models
fetch Models/silero_vad.onnx f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31 \
  https://raw.githubusercontent.com/dkaraush/tinyasr/c2e03f26442ab2e4b9e14c3919a85eede2f86d84/models/silero_vad.onnx.gz
fetch Models/silero-vad-v6.2-F32.gguf 0d871a800c420fdd5d1b17a3aea4296d1c39608f0ff4a9295eb76457eb1c88e6 \
  https://huggingface.co/handy-computer/silero-vad-v6.2-gguf/resolve/a9b2d61c20ae4ddf3644edb34969e8185a485448/silero-vad-v6.2-F32.gguf
echo "The voice detectors are ready"
