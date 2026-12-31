#!/bin/bash
# Prints the memory of the running menu bar app, and the peak of one dictation taken from a recording.
# Usage: scripts/measure.sh recording.wav en|ta    (16 kHz mono)
set -euo pipefail
cd "$(dirname "$0")/.."

megabytes() { awk '{ printf "%.0f MB\n", $1 / 1000000 }'; }

if pid=$(pgrep -f 'Tom.app/Contents/MacOS/Tom$'); then
  echo "Menu bar app: $(footprint -f bytes "$pid" | awk '/Footprint:/ { print $(NF - 5) }' | megabytes)"
else
  echo "Menu bar app: not running"
fi
usage=$(/usr/bin/time -l build/Tom.app/Contents/MacOS/Tom --file "$1" "$2" 2>&1 >/dev/null)
echo "Dictation, at its peak: $(awk '/peak memory footprint/ { print $1 }' <<< "$usage" | megabytes)"
