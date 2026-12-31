#!/bin/bash
# Lets the Tom in a disk image write down a sentence that the Mac says, with the model that everybody gets and with one of
# the bigger ones. Usage: scripts/smoke-test.sh dist/Tom-0.6.0.dmg
set -euo pipefail
image=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
cd "$(dirname "$0")/.."

mkdir -p build
folder=$(mktemp -d "$PWD/build/try.XXXXXX")
trap 'hdiutil detach -quiet "$folder/image" && rm -r "$folder"' EXIT
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$folder/image" "$image"
codesign --verify --strict "$folder/image/Tom.app"

# A home of its own, with the models that the window would download.
models="$folder/home/Library/Application Support/Tom/Models"
version=$(grep -oE 'TinyASR/resolve/[0-9a-f]{40}' Sources/TomCore/SpeechModel.swift | cut -d/ -f2-)
nano=$(grep -oE 'handy-computer/cohere-transcribe-2.0-nano-gguf/[^"]+' Sources/TomCore/SpeechModel.swift)
mkdir -p "$models"
curl -fsSL --retry 3 "https://huggingface.co/TelegramMessenger/TinyASR/$version/models/en-ru-uk.tzf.gz" | gunzip > "$models/en-ru-uk.tzf"
curl -fsSL --retry 3 "https://huggingface.co/$nano" -o "$models/$(basename "$nano")"

say -v Samantha -o "$folder/sentence.wav" --data-format=LEI16@16000 "Please review the pull request before the call."
for model in tinyasr-en cohere-2-nano; do
  text=$(CFFIXED_USER_HOME="$folder/home" "$folder/image/Tom.app/Contents/MacOS/Tom" --file "$folder/sentence.wav" $model)
  echo "On macOS $(sw_vers -productVersion), $model wrote: $text"
  grep -qi "review the pull request" <<< "$text"
done
