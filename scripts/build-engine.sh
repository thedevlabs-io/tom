#!/bin/bash
# Builds the two engines from pinned commits: Vendor/libtinyasr.a, which needs Rust, and Vendor/libtranscribe.a, which
# needs CMake.
set -euo pipefail
cd "$(dirname "$0")/.."

# Gets one commit of a repository without its history. The folders after it are the only ones that are needed.
fetch() {
  local source=Vendor/$1 address=$2 commit=$3
  shift 3
  git init -q "$source"
  git -C "$source" config remote.origin.url "$address"
  git -C "$source" sparse-checkout set "$@"
  git -C "$source" fetch -q --depth 1 --filter=blob:none origin "$commit"
  git -C "$source" checkout -q "$commit"
}

# The repository also holds 2 GB of models, which Tom downloads when the user wants one.
fetch tinyasr https://github.com/dkaraush/tinyasr c2e03f26442ab2e4b9e14c3919a85eede2f86d84 src include
cargo build --release --features c-api --manifest-path Vendor/tinyasr/Cargo.toml
cp Vendor/tinyasr/target/release/libtinyasr.a Vendor/
cp Vendor/tinyasr/include/tinyasr.h Sources/CTinyASR/

fetch transcribe https://github.com/handy-computer/transcribe.cpp fcdf11ce393741db1bf7a84c9d3b6d74c6684866 cmake ggml include src
build=Vendor/transcribe/build
cmake -S Vendor/transcribe -B "$build" -DCMAKE_BUILD_TYPE=Release -DBUILD_SHARED_LIBS=OFF -DCMAKE_OSX_DEPLOYMENT_TARGET=15.0 \
  -DGGML_NATIVE=OFF -DTRANSCRIBE_BUILD_EXAMPLES=OFF -DTRANSCRIBE_BUILD_TESTS=OFF > /dev/null
# Without a number, all compilers start at once, and a Mac with little memory almost stands still.
cmake --build "$build" --parallel "$(sysctl -n hw.ncpu)" > /dev/null
libtool -static -no_warning_for_no_symbols -o Vendor/libtranscribe.a "$build"/src/libtranscribe.a \
  "$build"/ggml/src/libggml.a "$build"/ggml/src/libggml-base.a "$build"/ggml/src/libggml-cpu.a \
  "$build"/ggml/src/ggml-metal/libggml-metal.a
cp Vendor/transcribe/include/transcribe.h Vendor/transcribe/include/transcribe/vad.h Sources/CTranscribe/
echo "Built Vendor/libtinyasr.a and Vendor/libtranscribe.a"
