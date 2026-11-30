#!/usr/bin/env python3
"""Build the step catalog that `--plugins` uses.

The steps and their parameters come from allAscii.zip, which
pipeline-steps-doc-generator builds every week from the latest release of
each plugin for https://www.jenkins.io/doc/pipeline/steps/. The plugin
dependencies come from the update center. The catalog is a
jenkins-lint-steps file, with one step per line so that a change reads
well in a diff.

Usage:
    python3 crates/jenkins-lint/scripts/steps_catalog.py [--zip FILE] [--update-center FILE]
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import urllib.request
import zipfile
from html.parser import HTMLParser
from io import BytesIO
from pathlib import Path
from typing import Iterator

ALL_ASCII = "https://reports.jenkins.io/allAscii.zip"
UPDATE_CENTER = "https://updates.jenkins.io/current/update-center.actual.json"
OUT = Path(__file__).resolve().parent.parent / "catalog" / "steps.json"

# Nested objects are described this deep, as docs/export-steps.groovy does.
DEPTH = 2

# Steps whose arguments are not a plain parameter list: their parameters
# are not checked.
FREE_FORM = {"parallel", "step", "wrap"}

# Global variables, which the docs leave out. These, and the symbols of all
# plugins, are known whatever the plugins: code that calls one is not
# reported.
GLOBALS = [
    "currentBuild",
    "docker",
    "env",
    "manager",
    "openshift",
    "params",
    "pipeline",
    "scm",
]

ATOMIC = {
    "String": "string",
    "char": "string",
    "boolean": "boolean",
    "Boolean": "boolean",
    "int": "integer",
    "long": "integer",
    "short": "integer",
    "Integer": "integer",
    "Long": "integer",
    "double": "number",
    "float": "number",
    "Double": "number",
    "Float": "number",
}


class Node:
    def __init__(self, tag: str, parent: Node | None = None):
        self.tag = tag
        self.parent = parent
        self.children: list[Node | str] = []

    def text(self) -> str:
        return "".join(c if isinstance(c, str) else c.text() for c in self.children)

    def own_text(self) -> str:
        return "".join(c for c in self.children if isinstance(c, str))

    def kids(self, tag: str) -> list[Node]:
        return [c for c in self.children if isinstance(c, Node) and c.tag == tag]


VOID = frozenset({"br", "img", "hr", "input", "meta", "link", "wbr"})


class Tree(HTMLParser):
    """A forgiving HTML tree: an end tag closes up to its start tag."""

    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.root = self.cur = Node("root")

    def handle_starttag(self, tag, attrs):
        if tag in VOID:
            return
        node = Node(tag, self.cur)
        self.cur.children.append(node)
        self.cur = node

    def handle_endtag(self, tag):
        node: Node | None = self.cur
        while node is not None and node.tag != tag:
            node = node.parent
        if node is not None and node.parent is not None:
            self.cur = node.parent

    def handle_data(self, data):
        self.cur.children.append(data)


def atomic(name: str) -> dict:
    name = name.strip()
    match = re.match(r"Array / List of (.*)", name)
    if match:
        return {"type": "list", "of": atomic(match.group(1))}
    return {"type": ATOMIC.get(name, "unknown")}


def params(ul: Node, depth: int) -> dict[str, dict]:
    out = {}
    for li in ul.kids("li"):
        codes = li.kids("code")
        if not codes:
            continue
        name, _, type_name = codes[0].text().strip().partition(" : ")
        p = describe(li, type_name, depth)
        if "(optional)" not in li.own_text():
            p["required"] = True
        out[name.strip()] = p
    return out


def option_name(li: Node) -> str | None:
    """The symbol of a choice, also when it links to its own page."""
    for code in li.kids("code"):
        return code.text().strip()
    for span in li.kids("span"):
        for a in span.kids("a"):
            for code in a.kids("code"):
                return code.text().strip()
    return None


def choice_symbols(node: Node, out: set[str]) -> None:
    """The symbols of every choice in a page, at any depth."""
    for child in node.children:
        if isinstance(child, str):
            continue
        bold = child.kids("b") if child.tag == "ul" else []
        if bold and bold[0].text().strip().endswith("Nested Choice of Objects"):
            for option in child.kids("li"):
                name = option_name(option)
                if name and not name.startswith("$class"):
                    out.add(name)
        choice_symbols(child, out)


def tree(html: str) -> Node:
    t = Tree()
    t.feed(html)
    t.close()
    return t.root


def describe(li: Node, type_name: str, depth: int) -> dict:
    if type_name:
        return atomic(type_name)
    for sub in li.kids("ul"):
        bold = sub.kids("b")
        label = bold[0].text().strip() if bold else ""
        listed = label.startswith("Array / List of ")
        kind = label[len("Array / List of ") :] if listed else label
        if kind == "Nested Object":
            o: dict = {"type": "object"}
            if depth > 0:
                o["params"] = params(sub, depth - 1)
            return {"type": "list", "of": o} if listed else o
        if kind == "Nested Choice of Objects":
            of = []
            for option in sub.kids("li"):
                symbol = option_name(option)
                if symbol is None:
                    continue
                match = re.match(r"\$class: '(.*)'", symbol)
                of.append(
                    {"name": None, "class": match.group(1)}
                    if match
                    else {"name": symbol}
                )
            o = {"type": "choice", "of": of}
            return {"type": "list", "of": o} if listed else o
        for value in sub.kids("li"):
            b = value.kids("b")
            if b and b[0].text().strip() == "Values:":
                return {
                    "type": "enum",
                    "values": [c.text().strip() for c in value.kids("code")],
                }
    return {"type": "unknown"}


STEP = re.compile(r"^=== `([^`]+)`: .*$", re.MULTILINE)


def steps_of(text: str, plugin: str) -> Iterator[dict]:
    """The steps of one plugin's page."""
    heads = list(STEP.finditer(text))
    for i, head in enumerate(heads):
        end = heads[i + 1].start() if i + 1 < len(heads) else len(text)
        root = tree(text[head.end() : end])
        step: dict = {"name": head.group(1), "plugin": plugin}
        if step["name"] not in FREE_FORM:
            lists = root.kids("ul")
            step["params"] = params(lists[0], DEPTH) if lists else {}
        yield step


def catalog(zip_bytes: bytes, update_center: dict) -> dict:
    steps = []
    symbols: set[str] = set()
    with zipfile.ZipFile(BytesIO(zip_bytes)) as z:
        for name in sorted(z.namelist()):
            if not name.endswith(".adoc"):
                continue
            text = z.read(name).decode("utf-8")
            # params/ has the pages of large symbols, such as scmGit, which
            # the step pages link to.
            if name.startswith("params/"):
                title = re.search(r"^== (\S+)\s*$", text, re.MULTILINE)
                if title:
                    symbols.add(title.group(1))
            elif "/" not in name:
                steps.extend(steps_of(text, name[: -len(".adoc")]))
            choice_symbols(tree(text), symbols)
    dependencies = {
        name: sorted(
            d["name"] for d in plugin.get("dependencies", []) if not d.get("optional")
        )
        for name, plugin in sorted(update_center["plugins"].items())
    }
    return {
        "format": "jenkins-lint-steps",
        "version": 1,
        "jenkins": update_center["core"]["version"],
        "globals": GLOBALS,
        # A step's name is left out: without its plugin, it is unknown.
        "symbols": sorted(symbols - {step["name"] for step in steps}),
        "dependencies": dependencies,
        "steps": sorted(steps, key=lambda s: (s["name"], s["plugin"])),
    }


def compact(value) -> str:
    return json.dumps(value, separators=(",", ":"), ensure_ascii=False)


def dumps(doc: dict) -> str:
    """JSON with one symbol, one plugin's dependencies and one step a line."""
    symbols = ",\n".join(f"  {compact(s)}" for s in doc["symbols"])
    deps = ",\n".join(
        f"  {compact(k)}:{compact(v)}" for k, v in doc["dependencies"].items()
    )
    steps = ",\n".join(f"  {compact(s)}" for s in doc["steps"])
    head = ",".join(
        f"{compact(k)}:{compact(doc[k])}"
        for k in ("format", "version", "jenkins", "globals")
    )
    return (
        f'{{{head},\n"symbols":[\n{symbols}\n],\n"dependencies":{{\n{deps}\n}},\n'
        f'"steps":[\n{steps}\n]}}\n'
    )


def fetch(url: str) -> bytes:
    request = urllib.request.Request(
        url, headers={"User-Agent": "jenkins-lint-catalog"}
    )
    with urllib.request.urlopen(request, timeout=120) as response:
        return response.read()


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--zip", type=Path, help=f"allAscii.zip, instead of {ALL_ASCII}"
    )
    parser.add_argument(
        "--update-center",
        type=Path,
        help=f"update-center.actual.json, instead of {UPDATE_CENTER}",
    )
    parser.add_argument("--out", type=Path, default=OUT)
    args = parser.parse_args(argv)
    zip_bytes = args.zip.read_bytes() if args.zip else fetch(ALL_ASCII)
    uc = json.loads(
        args.update_center.read_text() if args.update_center else fetch(UPDATE_CENTER)
    )
    doc = catalog(zip_bytes, uc)
    if len(doc["steps"]) < 1000:
        print(
            f"only {len(doc['steps'])} steps: allAscii.zip looks broken",
            file=sys.stderr,
        )
        return 1
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(dumps(doc), encoding="utf-8")
    print(
        f"{len(doc['steps'])} steps of {len({s['plugin'] for s in doc['steps']})} plugins, Jenkins {doc['jenkins']}"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
