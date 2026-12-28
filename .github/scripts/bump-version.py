#!/usr/bin/env python3
"""Sets the package version in Cargo.toml and Cargo.lock."""

import pathlib
import re
import sys


def replace_once(path: str, pattern: str, replacement: str) -> None:
    file = pathlib.Path(path)
    updated, count = re.subn(pattern, replacement, file.read_text(), count=1, flags=re.MULTILINE)
    if count != 1:
        sys.exit(f"{path}: nothing matches {pattern}")
    file.write_text(updated)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(f"usage: {sys.argv[0]} VERSION")
    version = sys.argv[1]
    replace_once("Cargo.toml", r'^version = "[^"]+"', f'version = "{version}"')
    replace_once("Cargo.lock", r'(name = "vyoo-desktop"\nversion = ")[^"]+', rf"\g<1>{version}")
