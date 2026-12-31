#!/usr/bin/env python3
"""Makes Resources/words.txt.gz, the words that Tom takes for ordinary ones, from the SCOWL word lists.

Usage: scripts/build-words.py scowl-2020.12.07.tar.gz    (from https://sourceforge.net/projects/wordlist)
"""
import gzip
import re
import sys
import tarfile
from pathlib import Path

# Up to size 60, as in most spelling checkers. Bigger lists have rare words that are more likely to be mistakes.
WANTED = re.compile(r".*/final/(english|american|british|british_z)-(words|upper|proper-names|contractions)\.(10|20|35|40|50|55|60)$")

words = set()
with tarfile.open(sys.argv[1]) as archive:
    for file in archive:
        if WANTED.match(file.name):
            words.update(archive.extractfile(file).read().decode("iso-8859-1").split())
target = Path(__file__).parent.parent / "Resources" / "words.txt.gz"
target.write_bytes(gzip.compress("\n".join(sorted(words, key=str.encode)).encode(), 9, mtime=0))
print(len(words), "words,", target.stat().st_size, "bytes")
