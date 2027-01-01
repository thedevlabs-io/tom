#!/usr/bin/env python3
"""Prints the licences of the Rust crates inside Tom, for all systems. The packages contain this list."""

import json
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

TARGETS = ["aarch64-apple-darwin", "x86_64-unknown-linux-gnu", "x86_64-pc-windows-msvc"]
MIT = "Permission is hereby granted, free of charge"
RULE = "-" * 100


def cargo(*arguments):
    return subprocess.run(["cargo", *arguments], check=True, capture_output=True, text=True, encoding="utf-8").stdout


def names_in_tom():
    """What is only needed to build or test isn't part of it."""
    for target in TARGETS:
        tree = cargo("tree", "--locked", "-e", "normal", "--target", target, "-p", "tom", "-p", "tom-engine",
                     "--prefix", "none", "--format", "{p}")
        for line in filter(None, tree.splitlines()):
            name, version = line.split()[:2]
            yield name, version.removeprefix("v")


def texts(package):
    """Tom uses a crate under the MIT License if the crate lets it choose, because that is the shortest."""
    folder = Path(package["manifest_path"]).parent
    files = sorted(file for file in folder.iterdir() if re.match(r"(?i)(licen[cs]e|copying|notice|unlicense)", file.name))
    found = [file.read_text(encoding="utf-8", errors="replace").strip() for file in files if file.is_file()]
    may_choose = "MIT" in re.split(r" OR |/", package["license"])
    return [text for text in found if may_choose and MIT in text][:1] or found


def main():
    sys.stdout.reconfigure(encoding="utf-8", newline="\n")
    packages = {(package["name"], package["version"]): package
                for package in json.loads(cargo("metadata", "--locked", "--format-version", "1"))["packages"]}
    crates_with = defaultdict(list)
    without_text = []
    for name in sorted(set(names_in_tom())):
        package = packages[name]
        if package["source"] is None:
            continue
        title = f"{name[0]} {name[1]}, {package['license']}, {package['repository'] or 'https://crates.io/crates/' + name[0]}"
        for text in texts(package):
            crates_with[text].append(title)
        if not texts(package):
            authors = [re.sub(r" <.*>", "", author) for author in package["authors"]]
            without_text.append(f"{title}, by {', '.join(authors) or 'its contributors'}")

    print("Tom includes these Rust crates. Each list is followed by the licence of the crates in it.")
    for text, titles in sorted(crates_with.items(), key=lambda item: item[1]):
        print(f"\n{RULE}\n\n" + "\n".join(titles) + f"\n\n{text}")
    print(f"\n{RULE}\n\nThese crates only name their licence. The texts are above, and at https://spdx.org/licenses.\n")
    print("\n".join(without_text))


main()
