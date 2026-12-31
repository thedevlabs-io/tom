#!/bin/bash
# Prints what CHANGELOG.md says about the version in Resources/Info.plist, as the notes of its release.
set -euo pipefail
cd "$(dirname "$0")/.."

version=$(sed -n '/CFBundleShortVersionString/{n;s/.*<string>\(.*\)<\/string>.*/\1/p;}' Resources/Info.plist)
notes=$(awk -v heading="## [$version]" 'index($0, "## [") == 1 { found = index($0, heading) == 1; next } found' CHANGELOG.md)
if [ -z "${notes//[[:space:]]/}" ]; then
  echo "CHANGELOG.md says nothing about version $version." >&2
  exit 1
fi
sed '/./,$!d' <<< "$notes"
