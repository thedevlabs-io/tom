#!/bin/bash
# Installs Tom from dist in a distribution of Linux and uses it there: Tom writes down a recording, shows its window, types what
# it hears while a key is held, and records a meeting. The screen, the keys and the sound are simulated outside the container,
# so that nothing is in it but what Tom's package asks for.
# Needs Podman, Xvfb, xdotool, xclip, xterm, ImageMagick and PulseAudio. Usage: scripts/smoke-test-linux.sh debian:12
set -euo pipefail
cd "$(dirname "$0")/.."

image=$1
distribution=$(basename "${image//:/-}")
package=dist/Tom-$(scripts/version.sh)-linux-$(uname -m)
pictures=build/test/pictures
mkdir -p "$pictures"
scripts/fetch-test-files.sh

export DISPLAY=:7
Xvfb $DISPLAY -ac -screen 0 1280x800x24 > /dev/null 2>&1 &
trap '[ $? = 0 ] || podman exec tom-test cat /tmp/tom.log; kill %1; podman rm -f -t 0 tom-test > /dev/null 2>&1' EXIT
pactl info > /dev/null 2>&1 || pulseaudio --start --exit-idle-time=-1
pactl list short sinks | grep -q test-voice || {
  pactl load-module module-null-sink sink_name=test-speakers
  pactl load-module module-null-sink sink_name=test-voice
  pactl load-module module-remap-source master=test-voice.monitor source_name=test-microphone
} > /dev/null
pactl set-default-source test-microphone
pactl set-default-sink test-speakers

podman run --rm -d --name tom-test --ipc host -v "$PWD:/tom" -w /tom -v /tmp/.X11-unix:/tmp/.X11-unix \
  -v "${XDG_RUNTIME_DIR:-/run/user/$UID}/pulse/native:/pulse" -e PULSE_SERVER=unix:/pulse -e DISPLAY -e TOM_HOME=/tmp/tom \
  "$image" sleep infinity > /dev/null
inside() {
  podman exec tom-test "$@"
}

echo "Installing Tom in $image"
chmod +x "$package.AppImage"
inside sh -euc '
  cp -r build/test/home $TOM_HOME
  echo "{\"shortcuts\":{\"recordMeeting\":\"F9\"}}" > $TOM_HOME/settings.json
  if command -v apt-get; then
    apt-get update -qq && DEBIAN_FRONTEND=noninteractive apt-get install -qq -y --no-install-recommends "./$0.deb"
  elif command -v dnf; then
    dnf install -q -y --nogpgcheck "./$0.rpm"
  elif command -v zypper; then
    # It reports 106 when one of the download servers was away.
    zypper -q --non-interactive install --allow-unsigned-rpm "./$0.rpm" || [ $? = 106 ]
  elif command -v pacman; then
    pacman -Syu --noconfirm && pacman -U --noconfirm "./$0.pkg.tar.zst"
  elif command -v apk; then
    apk add --allow-untrusted "./$0.apk"
  fi' "$package" > build/test/install.log 2>&1 || { tail -20 build/test/install.log; exit 1; }

says_the_sentence() {
  grep -qi "what you can do for your country"
}
understands() {
  local text
  text=$(inside "$@")
  echo "$* wrote: $text"
  says_the_sentence <<< "$text"
}
understands tom --file build/test/speech.wav tinyasr-en
times=$(inside tom --transcribe build/test/speech.wav en --times)
echo "With times: $times"
grep -qE '^\[[0-9.]+-(9|10|11)\.[0-9]+\] .*your country' <<< "$times"
# Alpine Linux has another C library, which these don't work with.
if [ "$distribution" != alpine-latest ]; then
  understands tom --file build/test/speech.wav cohere-2-nano
  understands "$package.AppImage" --appimage-extract-and-run --file build/test/speech.wav tinyasr-en
fi

podman exec -d tom-test sh -c 'tom 2> /tmp/tom.log'
timeout 20 xdotool search --sync --name '^Tom$' > /dev/null
sleep 2
import -window root "$pictures/$distribution-window.png"

# By their codes. With their names, xdotool sometimes presses another key as well.
right_control=105
f9=75
typed=$(mktemp build/test/typed.XXXXXX)
xterm -e "cat > $typed" &
timeout 20 xdotool search --sync --class xterm windowfocus
xdotool keydown $right_control
sleep 1
paplay --device=test-voice build/test/speech.wav
import -window root "$pictures/$distribution-listening.png"
xdotool keyup $right_control
sleep 5
xdotool key Return ctrl+d
sleep 1
echo "Tom typed: $(cat "$typed")"
says_the_sentence < "$typed"
xclip -selection clipboard -o | says_the_sentence

xdotool key $f9
sleep 3
paplay --device=test-voice build/test/speech.wav
paplay --device=test-speakers build/test/speech.wav
import -window root "$pictures/$distribution-meeting.png"
sleep 2
xdotool key $f9
sleep 5
if pgrep -f "tom --meeting" > /dev/null; then
  echo "The meeting doesn't end." >&2
  exit 1
fi
lines=$(inside sh -c 'cat $TOM_HOME/Meetings/*/lines.jsonl')
echo "The meeting: $lines"
for speaker in you others; do
  grep "\"$speaker\"" <<< "$lines" | says_the_sentence
done
echo "The waiting app takes $(awk '/VmRSS/ { printf "%.1f MB", $2 / 1000 }' "/proc/$(pgrep -xo tom)/status")"
echo "Tom works in $image"
