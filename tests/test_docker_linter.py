"""End to end: `jenkins-lint --remote` against a real Jenkins in Docker.

Builds tests/jenkins-server/ and starts it (tests/jenkins_server.py), then checks files
with the jenkins-lint binary. Not run by default: it needs Docker and a few
minutes for the first build and boot.

Run with::

    cargo build --manifest-path crates/jenkins-lint/Cargo.toml
    pytest tests/test_docker_linter.py -v -m docker

JENKINS_LINT_BIN names another binary.
"""

import json
import os
import re
import shutil
import subprocess
import urllib.error
import urllib.parse
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import pytest

from . import jenkins_server

pytestmark = pytest.mark.docker

ROOT = Path(__file__).resolve().parent.parent
GOOD = ROOT / "tests" / "Jenkinsfile"
BAD = ROOT / "tests" / "Jenkinsfile.fail"
CASES = ROOT / "crates" / "jenkins-lint" / "tests" / "jenkins"


def binary() -> str:
    if os.environ.get("JENKINS_LINT_BIN"):
        return os.environ["JENKINS_LINT_BIN"]
    exe = "jenkins-lint.exe" if os.name == "nt" else "jenkins-lint"
    for profile in ("debug", "release"):
        built = ROOT / "crates" / "jenkins-lint" / "target" / profile / exe
        if built.exists():
            return str(built)
    return shutil.which("jenkins-lint") or "jenkins-lint"


@pytest.fixture(scope="module")
def jenkins_url():
    """Build tests/jenkins-server/, start Jenkins once for the module, then remove it."""
    with jenkins_server.running() as url:
        yield url


def lint(url, *args):
    # --no-config: the repository's .jenkins-lint.yml skips the test files.
    env = {k: v for k, v in os.environ.items() if not k.startswith("JENKINS_")}
    return subprocess.run(
        [binary(), "--no-config", "--remote", url, "--verbose", *map(str, args)],
        capture_output=True,
        text=True,
        encoding="utf-8",
        env=env,
        check=False,
    )


def test_valid_file_is_validated_by_jenkins(jenkins_url):
    proc = lint(jenkins_url, GOOD)
    assert proc.returncode == 0, proc.stderr
    assert f"✓ {GOOD}: Valid" in proc.stdout
    assert "Jenkinsfile successfully validated" in proc.stdout


def test_invalid_file_is_reported_offline(jenkins_url):
    proc = lint(jenkins_url, BAD)
    assert proc.returncode == 1
    assert 'Not a valid section definition: "agent"' in proc.stderr
    assert "Validating" not in proc.stdout


@pytest.mark.parametrize(
    "source",
    [
        "node {\n    stage('Build') {\n        sh 'make'\n    }\n}\n",
        "node {\n    stage('Build') {\n        sh 'make || error \"failed\"'\n    }\n}\n",
    ],
    ids=["scripted", "scripted-with-error-word"],
)
def test_scripted_file_is_not_sent(jenkins_url, tmp_path, source):
    path = tmp_path / "Jenkinsfile"
    path.write_text(source)
    proc = lint(jenkins_url, path)
    assert proc.returncode == 0, proc.stderr
    assert "Valid (Scripted)" in proc.stdout


def test_jenkins_knows_what_the_engine_cannot(jenkins_url, tmp_path):
    """A step parameter only the plugin knows: offline passes, Jenkins fails."""
    path = tmp_path / "Jenkinsfile"
    path.write_text(
        "pipeline {\n  agent any\n  stages {\n    stage('A') {\n      steps {\n"
        "        timeout(tim: 5) { echo 'x' }\n      }\n    }\n  }\n}\n"
    )
    proc = lint(jenkins_url, path)
    assert proc.returncode == 1, proc.stdout
    assert f"✗ {path}: rejected by Jenkins" in proc.stderr


def test_validate_endpoint_works_without_crumb(jenkins_url):
    """The endpoint answers a POST without a crumb.

    tests/jenkins-server/jenkins.yaml enables the crumb issuer, but the container runs
    unsecured. If this fails, CSRF protection blocks anonymous requests,
    which breaks the other tests here and corpus/compare.py.
    """
    status, body = ask(
        jenkins_url,
        "pipeline {\n agent any\n stages { stage('X') { steps { echo 'hi' } } }\n}\n",
    )
    assert status == 200
    if body.strip().startswith("{"):
        assert json.loads(body).get("status") == "ok"


def ask(url, source):
    """The HTTP status and the text of Jenkins's own validator."""
    data = urllib.parse.urlencode({"jenkinsfile": source}).encode()
    request = urllib.request.Request(
        f"{url}/pipeline-model-converter/validate", data=data
    )
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return response.status, response.read().decode()
    except urllib.error.HTTPError as e:
        return e.code, ""


def plain(message):
    """One line, without the lists of names that depend on the plugins."""
    message = " ".join(message.split()).rstrip(".")
    return re.sub(r"\[\w+(, \w+)+\]", "[...]", message)


def recorded(lines):
    """What tests/jenkins/expected.txt says Jenkins answers."""
    said = [x[11:] for x in lines if x.startswith("# Jenkins: ")]
    also = [x[24:] for x in lines if x.startswith("# Jenkins also reports: ")]
    ours = [x[7:] for x in lines if x.startswith("error: ")]
    return [x for x in (said or ours) + also if x != "valid"]


def disagreement(url, name, lines):
    """How Jenkins's answer differs from the recorded one, or None."""
    source = (CASES / f"{name}.groovy").read_text(encoding="utf-8")
    status, text = ask(url, source)
    want = [plain(m) for m in recorded(lines)]
    if any(m.startswith("no verdict") for m in want):
        return None if status == 500 else f"{name}: Jenkins has a verdict now: {text}"
    if status != 200:
        return f"{name}: HTTP {status}"
    if "did not contain the 'pipeline' step" in text:
        want = [m for m in want if not m.startswith("Jenkinsfile content")]
    elif "Jenkinsfile successfully validated" not in text:
        # A message goes on with its position and the line, so compare the start.
        got = re.split(r"^WorkflowScript: \d+: ", text, flags=re.MULTILINE)[1:]
        got = [plain(m) for m in got] or ["an error without a message"]
        new = [m for m in got if not any(m.startswith(w) for w in want)]
        gone = [w for w in want if not any(m.startswith(w) for m in got)]
        if want and not new and not gone:
            return None
        return f"{name}: recorded {want}, Jenkins says {text}"
    return f"{name}: recorded {want}, Jenkins says valid" if want else None


def test_cases_match_jenkins(jenkins_url):
    """Jenkins still answers what tests/jenkins/expected.txt records."""
    cases = {}
    for line in (CASES / "expected.txt").read_text(encoding="utf-8").splitlines():
        if line.startswith("[") and line.endswith("]"):
            lines = cases[line[1:-1]] = []
        elif cases and line:
            lines.append(line)
    assert cases
    with ThreadPoolExecutor(8) as pool:
        found = pool.map(lambda c: disagreement(jenkins_url, *c), cases.items())
        assert [d for d in found if d] == []
