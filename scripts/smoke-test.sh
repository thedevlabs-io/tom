#!/bin/bash
# Lets the Tom in a disk image write down a sentence that the Mac says. Usage: scripts/smoke-test.sh dist/Tom-0.5.0.dmg
set -euo pipefail
image=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
cd "$(dirname "$0")/.."

mkdir -p build
folder=$(mktemp -d "$PWD/build/try.XXXXXX")
trap 'hdiutil detach -quiet "$folder/image" && rm -r "$folder"' EXIT
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$folder/image" "$image"
codesign --verify --strict "$folder/image/Tom.app"

# The engine for the bigger models has to start, and to say that there is no model.
answer=$("$folder/image/Tom.app/Contents/MacOS/TomEngine" '{"model":"none","voiceDetector":"none","language":"en","vocabulary":[],"warmsUp":false}' || true)
grep -q '"problem"' <<< "$answer"

# A home of its own, with the language that the window would download.
models="$folder/home/Library/Application Support/Tom/Models"
version=$(grep -oE 'TinyASR/resolve/[0-9a-f]{40}' Sources/TomCore/SpeechModel.swift | cut -d/ -f2-)
mkdir -p "$models"
curl -fsSL --retry 3 "https://huggingface.co/TelegramMessenger/TinyASR/$version/models/en-ru-uk.tzf.gz" | gunzip > "$models/en-ru-uk.tzf"

say -v Samantha -o "$folder/sentence.wav" --data-format=LEI16@16000 "Please review the pull request before the call."
text=$(CFFIXED_USER_HOME="$folder/home" "$folder/image/Tom.app/Contents/MacOS/Tom" --file "$folder/sentence.wav" en)
echo "On macOS $(sw_vers -productVersion), Tom wrote: $text"
grep -qi "review the pull request" <<< "$text"
