"""Tests for crates/jenkins-lint/scripts/steps_catalog.py."""

import importlib.util
import json
import zipfile
from io import BytesIO
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "crates" / "jenkins-lint" / "scripts" / "steps_catalog.py"

spec = importlib.util.spec_from_file_location("steps_catalog", SCRIPT)
steps_catalog = importlib.util.module_from_spec(spec)
spec.loader.exec_module(steps_catalog)

# As the pages of allAscii.zip have them.
PAGE = """== Demo Plugin

=== `deploy`: Deploy
++++
<div><div>Deploys. <ul><li>not a parameter</li></ul></div></div>
<ul><li><code>target : String</code>
</li>
<li><code>retries : int</code> (optional)
</li>
<li><code>mode</code> (optional)
<ul><li><b>Values:</b> <code>FAST</code>, <code>SAFE</code></li></ul>
</li>
<li><code>registry</code>
<ul><b>Nested Object</b>
<li><code>url : String</code>
</li>
<li><code>credentialsId : String</code> (optional)
</li>
</ul></li>
<li><code>scm</code> (optional)
<ul><b>Nested Choice of Objects</b>
<li><span><a href="/doc/pipeline/steps/params/scmgit"><code>scmGit</code></a></span></li>
<li><code>$class: 'OldSCM'</code>
</li>
</ul></li>
<li><code>tags : Array / List of String</code> (optional)
</li>
</ul>
++++
=== `wrap`: General Build Wrapper
++++
<ul><li><code>delegate</code>
</li></ul>
++++
"""

# A large symbol has a page of its own.
SYMBOL_PAGE = """== pipelineTriggers

++++
<li><code>pipelineTriggers</code><div>
<ul><li><code>triggers</code>
<ul><b>Array / List of Nested Choice of Objects</b>
<li><code>deploy</code><div>
</div></li>
<li><code>cron</code><div>
<ul><li><code>spec : String</code>
</li>
</ul></div></li>
</ul></li>
</ul></div></li>
++++
"""

UPDATE_CENTER = {
    "core": {"version": "2.592"},
    "plugins": {
        "demo": {
            "dependencies": [
                {"name": "structs", "optional": False, "version": "1"},
                {"name": "git", "optional": True, "version": "1"},
            ]
        },
        "structs": {},
    },
}


def zipped(pages):
    data = BytesIO()
    with zipfile.ZipFile(data, "w") as z:
        for name, text in pages.items():
            z.writestr(name, text)
    return data.getvalue()


def test_catalog():
    pages = {"demo.adoc": PAGE, "params/pipelinetriggers.adoc": SYMBOL_PAGE}
    doc = steps_catalog.catalog(zipped(pages), UPDATE_CENTER)
    assert doc["jenkins"] == "2.592"
    assert doc["symbols"] == ["cron", "pipelineTriggers", "scmGit"]
    assert doc["dependencies"] == {"demo": ["structs"], "structs": []}
    deploy, wrap = doc["steps"]
    assert deploy == {
        "name": "deploy",
        "plugin": "demo",
        "params": {
            "target": {"type": "string", "required": True},
            "retries": {"type": "integer"},
            "mode": {"type": "enum", "values": ["FAST", "SAFE"]},
            "registry": {
                "type": "object",
                "params": {
                    "url": {"type": "string", "required": True},
                    "credentialsId": {"type": "string"},
                },
                "required": True,
            },
            "scm": {
                "type": "choice",
                "of": [{"name": "scmGit"}, {"name": None, "class": "OldSCM"}],
            },
            "tags": {"type": "list", "of": {"type": "string"}},
        },
    }
    # Its arguments are free-form: no parameters, so none are checked.
    assert wrap == {"name": "wrap", "plugin": "demo"}


def test_one_step_a_line():
    doc = steps_catalog.catalog(zipped({"demo.adoc": PAGE}), UPDATE_CENTER)
    text = steps_catalog.dumps(doc)
    assert json.loads(text) == doc
    assert text.count("\n") == 12


def test_the_bundled_catalog_is_up_to_date_with_its_format():
    path = ROOT / "crates" / "jenkins-lint" / "catalog" / "steps.json"
    doc = json.loads(path.read_text(encoding="utf-8"))
    assert steps_catalog.dumps(doc) == path.read_text(encoding="utf-8")
