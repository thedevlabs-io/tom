#!/bin/bash
# Prints the memory of the running menu bar app, and the peak of one dictation taken from a recording. A bigger model runs
# in a process of its own, which isn't in these figures.
# Usage: scripts/measure.sh recording.wav en|ta    (16 kHz mono)
set -euo pipefail
recording=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
cd "$(dirname "$0")/.."

megabytes() { awk '{ printf "%.0f MB\n", $1 / 1000000 }'; }

if pid=$(pgrep -f 'Tom.app/Contents/MacOS/Tom$'); then
  echo "Menu bar app: $(footprint -f bytes "$pid" | awk '/Footprint:/ { print $(NF - 5) }' | megabytes)"
else
  echo "Menu bar app: not running"
fi
if ! usage=$(/usr/bin/time -l build/Tom.app/Contents/MacOS/Tom --file "$recording" "$2" 2>&1 >/dev/null); then
  head -1 <<< "$usage" >&2
  exit 1
fi
echo "Dictation, at its peak: $(awk '/peak memory footprint/ { print $1 }' <<< "$usage" | megabytes)"
