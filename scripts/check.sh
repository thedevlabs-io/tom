#!/bin/bash
# Checks the style, looks for mistakes and runs the tests, on every system.
set -euo pipefail
cd "$(dirname "$0")/.."

scripts/fetch-models.sh
case $(uname -s) in
  Linux) TRANSCRIBE_DIR=$(scripts/fetch-engine.sh "linux-$(uname -m)") && export TRANSCRIBE_DIR ;;
  MINGW* | MSYS*) TRANSCRIBE_DIR=$(cygpath -m "$(scripts/fetch-engine.sh windows-x86_64)") && export TRANSCRIBE_DIR ;;
esac
cargo fmt --check
cargo clippy --locked --workspace --all-targets -- -D warnings
# The engine for the bigger models has no tests of its own. The smoke tests use it.
cargo test --locked --workspace --exclude tom-engine
