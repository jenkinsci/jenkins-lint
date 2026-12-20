#!/usr/bin/env python3
"""Set the version of jenkins-lint.

The version is in crates/jenkins-lint/Cargo.toml, its Cargo.lock, and the
root pyproject.toml (its version and its jenkins-lint pin). The docs name
no version.

Usage:
    python3 crates/jenkins-lint/scripts/bump_version.py 2.5.0
"""

import re
import sys
from pathlib import Path

CARGO_TOML = Path("crates/jenkins-lint/Cargo.toml")
CARGO_LOCK = Path("crates/jenkins-lint/Cargo.lock")
PYPROJECT_TOML = Path("pyproject.toml")


def replace_once(path: Path, old: str, new: str) -> None:
    text = path.read_text()
    if text.count(old) != 1:
        sys.exit(f"{path}: expected one {old!r}")
    path.write_text(text.replace(old, new))


def main() -> None:
    new = sys.argv[1].removeprefix("v") if len(sys.argv) == 2 else ""
    if not re.fullmatch(r"\d+\.\d+\.\d+", new):
        sys.exit(__doc__)
    old = re.search(r'^version = "([^"]+)"', CARGO_TOML.read_text(), re.MULTILINE).group(1)
    if old == new:
        sys.exit(f"the version is already {new}")
    replace_once(CARGO_TOML, f'\nversion = "{old}"\n', f'\nversion = "{new}"\n')
    replace_once(CARGO_LOCK, f'name = "jenkins-lint"\nversion = "{old}"', f'name = "jenkins-lint"\nversion = "{new}"')
    replace_once(PYPROJECT_TOML, f'\nversion = "{old}"\n', f'\nversion = "{new}"\n')
    replace_once(PYPROJECT_TOML, f'"jenkins-lint=={old}"', f'"jenkins-lint=={new}"')
    print(f"{old} -> {new}")


if __name__ == "__main__":
    main()
