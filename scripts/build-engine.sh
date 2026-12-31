#!/bin/bash
# Builds Vendor/libtinyasr.a from a pinned tinyasr commit. Needs Rust (cargo).
set -euo pipefail
cd "$(dirname "$0")/.."

commit=c2e03f26442ab2e4b9e14c3919a85eede2f86d84
source=Vendor/tinyasr

if [ ! -d "$source/.git" ]; then
  git init -q "$source"
  git -C "$source" remote add origin https://github.com/dkaraush/tinyasr
  # The repository also holds 2 GB of models, which fetch-models.sh picks from.
  git -C "$source" sparse-checkout set src include
fi
git -C "$source" fetch -q --depth 1 --filter=blob:none origin "$commit"
git -C "$source" checkout -q "$commit"

cargo build --release --features c-api --manifest-path "$source/Cargo.toml"
cp "$source/target/release/libtinyasr.a" Vendor/
cp "$source/include/tinyasr.h" Sources/CTinyASR/
echo "Built Vendor/libtinyasr.a"
