#!/usr/bin/env python3
"""Build the plugin health catalog that the plugin rules use.

The scores come from the Plugin Health Score service, which plugins.jenkins.io
shows. Only the plugins the rules report are kept: an ongoing security
advisory, deprecated, an adoption score of 0, or a total of 60 or less. The
steps of those plugins come from catalog/steps.json, run steps_catalog.py
first. The security advisories of every plugin, with the versions each one
affects, come from the update center, for the versions a plugins.txt pins.

Usage:
    python3 crates/jenkins-lint/scripts/plugin_health.py [--scores FILE] [--update-center FILE]
"""

from __future__ import annotations

import argparse
import json
import re
import sys
import urllib.request
from collections import defaultdict
from pathlib import Path

SCORES = "https://plugin-health.jenkins.io/api/scores"
UPDATE_CENTER = "https://updates.jenkins.io/current/update-center.actual.json"
CATALOG = Path(__file__).resolve().parent.parent / "catalog"
OUT = CATALOG / "plugin-health.json"
FORMAT = "jenkins-lint-plugin-health"

# plugins.jenkins.io shows a score of 60 or less in red.
RED = 60


# Typos in the service's reasons.
TYPOS = {"releases more than": "released more than", "Ths plugin": "This plugin"}
UNKNOWN = "Cannot determine"


def reasons(category: dict) -> list[str]:
    """Why a category scored 0. A component the service could not run also
    scores 0, but says nothing about the plugin: it is left out."""
    out = []
    for c in category.get("components", []):
        if c.get("value", 0) > 0 or c.get("weight", 0) <= 0:
            continue
        rs = c.get("reasons", [])
        # The deprecation probe answers with the link to why, which the
        # scoring does not expect.
        if (
            rs[:1] == ["Cannot determine if the plugin is marked as deprecated or not."]
            and rs[1:2]
            and rs[1].startswith("https://")
        ):
            rs = ["Plugin is marked as deprecated.", rs[1]]
        for r in rs:
            if r.startswith(UNKNOWN):
                continue
            for typo, fixed in TYPOS.items():
                r = r.replace(typo, fixed)
            out.append(r)
    return out


def advisories(category: dict) -> list[dict]:
    out = []
    for c in category.get("components", []):
        for r in c.get("resolutions", []):
            out.append({"id": r["text"], "url": r["link"]})
    return out


def entry(score: dict) -> dict | None:
    details = score.get("details", {})
    e: dict = {"score": score["value"]}
    for key, why in (
        ("security", advisories),
        ("deprecation", reasons),
        ("adoption", reasons),
    ):
        category = details.get(key, {})
        if category.get("value", 100) == 0 and (found := why(category)):
            e[key] = found
    if len(e) == 1 and score["value"] > RED:
        return None
    return e


def affects(patterns: list[str], version: str) -> bool:
    """Whether a version matches, as Jenkins matches it: the whole string."""
    return any(re.fullmatch(p, version) for p in patterns)


def version_advisories(uc: dict) -> dict:
    """The advisories of each plugin, with the version patterns of the update
    center. `open`: the latest release still has it."""
    out: dict[str, list[dict]] = defaultdict(list)
    for w in uc["warnings"]:
        if w["type"] != "plugin":
            continue
        patterns = [v["pattern"] for v in w["versions"]]
        latest = uc["plugins"].get(w["name"], {}).get("version")
        a = {"id": w["id"], "url": w["url"], "versions": patterns}
        if latest is None or affects(patterns, latest):
            a["open"] = True
        out[w["name"]].append(a)
    return dict(sorted(out.items()))


def build(scores: dict, steps_catalog: dict, uc: dict) -> dict:
    plugins = {}
    for name, score in sorted(scores["plugins"].items()):
        e = entry(score)
        if e is not None:
            plugins[name] = e
    # A step name that two plugins have says nothing about which is used.
    owners: dict[str, set[str]] = defaultdict(set)
    for s in steps_catalog["steps"]:
        if s.get("plugin"):
            for n in [s["name"], *s.get("aliases", [])]:
                owners[n].add(s["plugin"])
    steps = {
        n: next(iter(p))
        for n, p in sorted(owners.items())
        if len(p) == 1 and next(iter(p)) in plugins
    }
    return {
        "format": FORMAT,
        "version": 1,
        "steps": steps,
        "plugins": plugins,
        "advisories": version_advisories(uc),
    }


def dumps(doc: dict) -> str:
    """One step and one plugin a line, so that a change reads well in a diff."""
    keys = ("steps", "plugins", "advisories")
    head = {k: v for k, v in doc.items() if k not in keys}
    lines = [json.dumps(head, separators=(",", ":"))[:-1] + ","]
    for key in keys:
        items = [
            f"  {json.dumps(k)}:{json.dumps(v, separators=(',', ':'), ensure_ascii=False)}"
            for k, v in doc[key].items()
        ]
        lines.append(f'"{key}":{{')
        lines.append(",\n".join(items))
        lines.append("}" if key == keys[-1] else "},")
    lines.append("}")
    return "\n".join(lines) + "\n"


def fetch(url: str) -> bytes:
    request = urllib.request.Request(
        url, headers={"User-Agent": "jenkins-lint plugin_health.py"}
    )
    with urllib.request.urlopen(request, timeout=120) as response:
        return response.read()


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--scores", type=Path, help=f"the scores, instead of {SCORES}")
    parser.add_argument(
        "--update-center",
        type=Path,
        help=f"update-center.actual.json, instead of {UPDATE_CENTER}",
    )
    args = parser.parse_args(argv)
    scores = json.loads(args.scores.read_text() if args.scores else fetch(SCORES))
    if len(scores.get("plugins", {})) < 1000:
        print(
            f"error: only {len(scores.get('plugins', {}))} plugins in the scores",
            file=sys.stderr,
        )
        return 1
    uc = json.loads(
        args.update_center.read_text() if args.update_center else fetch(UPDATE_CENTER)
    )
    doc = build(scores, json.loads((CATALOG / "steps.json").read_text()), uc)
    OUT.write_text(dumps(doc))
    p = doc["plugins"].values()
    print(
        f"{sum('security' in e for e in p)} plugins with a security advisory, "
        f"{sum('deprecation' in e for e in p)} deprecated, "
        f"{sum('adoption' in e for e in p)} with an adoption score of 0, "
        f"{len(doc['plugins'])} in all; "
        f"{sum(map(len, doc['advisories'].values()))} advisories of {len(doc['advisories'])} plugins"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
