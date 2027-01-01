#!/bin/bash
# Lets Tom update itself on a Mac. GitHub's place is taken by a small server, which offers the same app as version 999.0.0, and
# also some that Tom has to refuse. All copies have a name and a certificate of their own, so that they have nothing to do with
# an installed Tom. Usage: scripts/smoke-test-update-mac.sh build/Tom.app
set -euo pipefail
source=$(cd "$1" && pwd)
cd "$(dirname "$0")/.."

mkdir -p build
folder=$(mktemp -d "$PWD/build/update.XXXXXX")
app=$folder/installed/Tom.app
keychain=$folder/trial.keychain-db
# Before macOS 27, codesign only finds what is in the user's list of keychains. Another home folder has a list of its own.
person=$folder/person
server=
close_everything() {
  pkill -f "$app/Contents/MacOS/Tom" || true
  [ -z "$server" ] || kill "$server"
  HOME=$person security delete-keychain "$keychain"
  rm -rf "$folder"
}
trap close_everything EXIT

# Usage: make_certificate <name>
make_certificate() {
  openssl req -x509 -newkey rsa:2048 -nodes -keyout "$folder/key.pem" -out "$folder/certificate.pem" -days 2 -subj "/CN=$1" \
    -addext extendedKeyUsage=critical,codeSigning -addext keyUsage=critical,digitalSignature 2> /dev/null
  # macOS only reads the older kind, which newer versions of OpenSSL only write when they are asked.
  openssl pkcs12 -export -legacy -inkey "$folder/key.pem" -in "$folder/certificate.pem" -out "$folder/trial.p12" -passout pass:trial 2> /dev/null ||
    openssl pkcs12 -export -inkey "$folder/key.pem" -in "$folder/certificate.pem" -out "$folder/trial.p12" -passout pass:trial
  security import "$folder/trial.p12" -k "$keychain" -P trial -T /usr/bin/codesign > /dev/null
  security set-key-partition-list -S apple-tool:,apple: -s -k trial "$keychain" > /dev/null
}
mkdir -p "$person/Library/Preferences"
security create-keychain -p trial "$keychain"
security unlock-keychain -p trial "$keychain"
HOME=$person security list-keychains -d user -s "$keychain"
make_certificate "Tom trial"
make_certificate "Somebody else"

# Usage: make_app <place> <version> <certificate>
make_app() {
  mkdir -p "$(dirname "$1")"
  ditto "$source" "$1"
  plutil -replace CFBundleIdentifier -string io.thedevlabs.tom.trial "$1/Contents/Info.plist"
  plutil -replace CFBundleShortVersionString -string "$2" "$1/Contents/Info.plist"
  HOME=$person codesign --force --deep --options runtime --keychain "$keychain" --sign "$3" "$1" 2> "$folder/signing" || {
    cat "$folder/signing" >&2
    return 1
  }
}
version_of() {
  plutil -extract CFBundleShortVersionString raw "$1/Contents/Info.plist"
}

# Usage: offer <version of the app> <certificate> [checksum]. Every release says that it is version 999.0.0.
offer() {
  rm -rf "$folder/image" "$folder/home/Updates" "$folder/server/"*
  make_app "$folder/image/Tom.app" "$1" "$2"
  local image=$folder/server/Tom-999.0.0.dmg
  hdiutil create -quiet -srcfolder "$folder/image" -fs HFS+ -format UDZO "$image"
  cat > "$folder/server/latest" << END
{"tag_name": "v999.0.0", "assets": [{"name": "Tom-999.0.0.dmg", "size": $(stat -f %z "$image"),
  "digest": "sha256:${3:-$(shasum -a 256 "$image" | cut -d' ' -f1)}", "browser_download_url": "http://127.0.0.1:$port/Tom-999.0.0.dmg"}]}
END
}

# What the waiting app does when nobody has used Tom for a while.
update() {
  "$app/Contents/MacOS/Tom" --install-update --after-update < /dev/null | tee "$folder/news" | tail -2
}

mkdir -p "$folder/server" "$folder/home"
port=$((20000 + RANDOM % 20000))
python3 -m http.server "$port" --bind 127.0.0.1 --directory "$folder/server" > /dev/null 2>&1 &
server=$!
export TOM_HOME=$folder/home TOM_RELEASES=http://127.0.0.1:$port/latest
make_app "$app" 0.0.1 "Tom trial"

is_unchanged() {
  [ "$(version_of "$app")" = 0.0.1 ] && [ "$(ls "$folder/installed")" = Tom.app ]
}
# Usage: refuses <what it says>
refuses() {
  update || true
  grep -q "$1" "$folder/news"
  is_unchanged
}
offer 999.0.0 "Somebody else"
refuses "signed by the makers"
offer 998.0.0 "Tom trial"
refuses "says that it is 998.0.0"
offer 999.0.0 "Tom trial" "$(printf '0%.0s' {1..64})"
refuses "download was damaged"
if pgrep -f "$app/Contents/MacOS/Tom" > /dev/null; then
  echo "Tom has started something that it refused." >&2
  exit 1
fi

offer 999.0.0 "Tom trial"
# The user quits Tom while it is at work.
"$app/Contents/MacOS/Tom" --install-update --after-update <<< stop | grep -q restarting
is_unchanged

update
[ "$(version_of "$app")" = 999.0.0 ]
[ "$(ls "$folder/installed")" = Tom.app ]
codesign --verify --strict --deep "$app"
for _ in {1..50}; do
  started=$(pgrep -fl "$app/Contents/MacOS/Tom") && break
  sleep 0.2
done
grep -q -- --after-update <<< "$started"
echo "Tom updated itself on macOS $(sw_vers -productVersion)"
