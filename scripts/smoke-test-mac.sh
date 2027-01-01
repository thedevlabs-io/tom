#!/bin/bash
# Lets the Tom in a disk image write down a recording, with the model that everybody gets and with one of the bigger ones,
# and show its window. Usage: scripts/smoke-test-mac.sh dist/Tom-0.7.0.dmg
set -euo pipefail
image=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
cd "$(dirname "$0")/.."

scripts/fetch-test-files.sh
folder=$(mktemp -d "$PWD/build/try.XXXXXX")
trap 'hdiutil detach -quiet "$folder"' EXIT
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$folder" "$image"
codesign --verify --strict --deep "$folder/Tom.app"

system="macOS $(sw_vers -productVersion)"
export TOM_HOME=$PWD/build/test/home
tom=$folder/Tom.app/Contents/MacOS/Tom
for model in tinyasr-en cohere-2-nano; do
  text=$("$tom" --file build/test/speech.wav $model)
  echo "On $system, $model wrote: $text"
  grep -qi "what you can do for your country" <<< "$text"
done

times=$("$tom" --transcribe build/test/speech.wav en --times)
echo "With times: $times"
grep -qE '^\[[0-9.]+-(9|10|11)\.[0-9]+\] .*your country' <<< "$times"
scripts/smoke-test-update-mac.sh "$folder/Tom.app"

# The window closes when nobody is at the other end any more.
mkdir -p build/test/pictures
sleep 6 | "$tom" --window > /dev/null &
sleep 4
screencapture -x "build/test/pictures/$system.png"
wait $!
echo "Tom works on $system"
