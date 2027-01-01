#!/bin/bash
# Builds Tom for Windows and packs it into an installer and a .zip, in dist. Runs in the Bash that comes with Git, and needs
# Rust with llvm-tools, Python, Visual Studio with its C++ tools, and Inno Setup.
set -euo pipefail
cd "$(dirname "$0")/.."

scripts/fetch-models.sh
engine=$(scripts/fetch-engine.sh windows-x86_64)
TRANSCRIBE_DIR=$(cygpath -m "$engine")
# Tom's own programs then need none of the files that Visual Studio's programs usually come with.
RUSTFLAGS="-C target-feature=+crt-static"
export TRANSCRIBE_DIR RUSTFLAGS
cargo build --locked --profile dist -p tom -p tom-engine

folder=build/windows/Tom
rm -rf "$folder"
mkdir -p "$folder" dist
programs=${CARGO_TARGET_DIR:-target}/dist
cp "$programs/tom.exe" "$folder/Tom.exe"
cp "$programs/tom-engine.exe" "$engine"/bin/*.dll Models/silero_vad.onnx Models/silero-vad-v6.2-F32.gguf "$folder/"
# The engine of the bigger models does need them.
visual_studio=$("$(cygpath "$PROGRAMFILES (x86)")/Microsoft Visual Studio/Installer/vswhere.exe" -latest -products '*' -property installationPath)
for library in msvcp140 vcruntime140 vcruntime140_1; do
  cp "$(find "$(cygpath "$visual_studio")/VC/Redist/MSVC" -path "*/x64/*.CRT/$library.dll" | sort | tail -1)" "$folder/"
done
cp LICENSE THIRD_PARTY_NOTICES.md "$folder/"
python scripts/crate-licenses.py > "$folder/RUST_CRATES.txt"

version=$(scripts/version.sh)
"$(cygpath "$PROGRAMFILES (x86)")/Inno Setup 6/ISCC.exe" -Qp "-DVersion=$version" Resources/Windows/Tom.iss
(cd build/windows && "$(cygpath "$WINDIR")/System32/tar.exe" -a -cf "../../dist/Tom-$version-windows-x86_64.zip" Tom)
ls -l "$folder" dist
