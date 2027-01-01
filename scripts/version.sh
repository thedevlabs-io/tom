#!/bin/bash
# Prints the version in Cargo.toml. It counts for every system.
set -euo pipefail
cd "$(dirname "$0")/.."

sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml
