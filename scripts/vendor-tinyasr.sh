#!/bin/bash
# Gets TinyASR's source from a pinned commit into third-party/tinyasr. Tom keeps a copy, because Cargo would download the
# 2 GB of models that are in the same repository. After this, `git diff third-party` shows whether the copy was changed.
set -euo pipefail
cd "$(dirname "$0")/.."

commit=c2e03f26442ab2e4b9e14c3919a85eede2f86d84
source=$(mktemp -d "$PWD/target/tinyasr.XXXXXX")
trap 'rm -rf "$source"' EXIT
git init -q "$source"
git -C "$source" config remote.origin.url https://github.com/dkaraush/tinyasr
git -C "$source" sparse-checkout set src
git -C "$source" fetch -q --depth 1 --filter=blob:none origin "$commit"
git -C "$source" checkout -q "$commit"

rm -rf third-party/tinyasr
mkdir -p third-party/tinyasr
cp -R "$source"/{src,Cargo.toml,LICENSE} third-party/tinyasr/
echo "third-party/tinyasr is at $commit"
