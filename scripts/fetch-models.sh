#!/bin/bash
# Downloads the speech models into Models/ and checks them. Files that are already there are only checked.
set -euo pipefail
cd "$(dirname "$0")/.."

commit=c2e03f26442ab2e4b9e14c3919a85eede2f86d84
mkdir -p Models

fetch() {
  local file=$1 sha256=$2
  if [ ! -f "Models/$file" ]; then
    echo "Downloading $file"
    curl -fsSL "https://raw.githubusercontent.com/dkaraush/tinyasr/$commit/models/$file.gz" | gunzip > "Models/$file.part"
    mv "Models/$file.part" "Models/$file"
  fi
  echo "$sha256  Models/$file" | shasum -a 256 --check --quiet
}

fetch en-ru-uk.tzf 78ab8bfdf294829dcc804ec9403283bb9ce4e69483ea59812c49ea5934b7ee69
fetch ta-te-kn-ml.tzf f00f25e36f8c93b2fa5dc013551082da6084efc23154eab9f60aaf35500659e4
fetch silero_vad.onnx f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31
echo "Models are ready"
