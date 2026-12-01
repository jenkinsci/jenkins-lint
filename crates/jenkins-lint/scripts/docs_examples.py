#!/usr/bin/env python3
"""Keep the jenkins-lint output in the docs the same as the real output.

A console block after `<!-- example: NAME -->` is the output of its `$ `
commands, run in a copy of docs/examples/NAME, or in an empty directory. This script runs them and
writes their output into the block, or with --check fails if it differs.

Usage:
    python3 crates/jenkins-lint/scripts/docs_examples.py [--check] [--binary PATH]
"""

import argparse
import difflib
import os
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
DOCS = ROOT / "docs"
EXAMPLES = DOCS / "examples"
BLOCK = re.compile(r"(<!-- example: ([\w-]+) -->\n+```console\n)(.*?)(```)", re.DOTALL)


def run(binary: Path, name: str, block: str) -> str:
    commands = [line[2:] for line in block.splitlines() if line.startswith("$ ")]
    env = {k: v for k, v in os.environ.items() if not k.startswith("JENKINS_")}
    env.update(NO_COLOR="1", TERM="dumb")
    env.pop("FORCE_COLOR", None)
    out = []
    with tempfile.TemporaryDirectory() as tmp:
        cwd = Path(tmp) / name
        if (EXAMPLES / name).is_dir():
            shutil.copytree(EXAMPLES / name, cwd)
        else:
            cwd.mkdir()
        for command in commands:
            args = shlex.split(command)
            assert args[0] == "jenkins-lint", f"{name}: {command}"
            result = subprocess.run(
                [str(binary), *args[1:]],
                cwd=cwd,
                env=env,
                stdout=subprocess.PIPE,
                stderr=subprocess.STDOUT,
                text=True,
                encoding="utf-8",
                check=False,
            )
            output = "\n".join(
                line.rstrip() for line in result.stdout.rstrip().splitlines()
            )
            out.append(f"$ {command}\n{output}\n" if output else f"$ {command}\n")
    return "".join(out)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="fail if a block differs")
    default = ROOT / "crates/jenkins-lint/target/release/jenkins-lint"
    parser.add_argument("--binary", type=Path, default=default)
    args = parser.parse_args()

    stale = []
    for path in sorted(DOCS.rglob("*.md")):
        text = path.read_text(encoding="utf-8")

        def replace(m: re.Match) -> str:
            return m[1] + run(args.binary, m[2], m[3]) + m[4]

        new = BLOCK.sub(replace, text)
        if new == text:
            continue
        stale.append(path.relative_to(ROOT))
        if args.check:
            sys.stdout.writelines(
                difflib.unified_diff(
                    text.splitlines(True),
                    new.splitlines(True),
                    str(stale[-1]),
                    str(stale[-1]),
                )
            )
        else:
            path.write_text(new, encoding="utf-8")

    if stale and args.check:
        print(
            f"\n{len(stale)} file(s) out of date: run {Path(__file__).relative_to(ROOT)}"
        )
        return 1
    for path in stale:
        print(f"updated {path}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
