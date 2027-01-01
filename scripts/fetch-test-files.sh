#!/bin/bash
# Gets what the smoke tests need into build/test: a folder for Tom with two models, and a sentence that is in the public
# domain. John F. Kennedy says it.
set -euo pipefail
cd "$(dirname "$0")/.."

# As the window would download them.
addresses=$(grep -oE 'TinyASR/resolve/[0-9a-f]{40}|handy-computer/cohere-transcribe-2.0-nano-gguf/[^"]+' crates/tom-core/src/speech_model.rs)
tinyasr=$(grep TinyASR <<< "$addresses")
nano=$(grep nano <<< "$addresses")
models=build/test/home/Models
mkdir -p "$models"
download() {
  curl -fsSL --retry 3 "$1"
}
[ -f "$models/en-ru-uk.tzf" ] || download "https://huggingface.co/TelegramMessenger/$tinyasr/models/en-ru-uk.tzf.gz" | gunzip > "$models/en-ru-uk.tzf"
[ -f "$models/${nano##*/}" ] || download "https://huggingface.co/$nano" > "$models/${nano##*/}"
[ -f build/test/speech.wav ] || download https://raw.githubusercontent.com/ggml-org/whisper.cpp/41fc9dea6a4fe056424be86f61164413903fcff4/samples/jfk.wav > build/test/speech.wav
echo "The test files are in build/test"
