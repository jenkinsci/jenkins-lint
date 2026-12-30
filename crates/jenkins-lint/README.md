# jenkins-lint

Catch Jenkinsfile mistakes before they break your CI, without a Jenkins
controller: no server, no Docker, no JVM. One small binary checks Groovy
syntax, Declarative Pipeline structure and security, and reports errors with
the same wording as Jenkins's own validator. `--plugins` and `--steps` check
step names and parameters offline too, and `--remote` also validates the
files with your Jenkins, which knows its plugins.

![demo](https://raw.githubusercontent.com/jenkinsci/jenkins-lint/main/docs/assets/demo.gif)

```console
$ jenkins-lint Jenkinsfile
error: Invalid condition "alway" - valid conditions are [always, changed, fixed, regression, aborted, success, unsuccessful, unstable, failure, notBuilt, cleanup]
  --> Jenkinsfile:19:9
   |
19 |         alway {
   |         ^

high[secret-interpolation]: TOKEN is a secret, and Groovy interpolates it into the sh script: the process arguments show it, and shell metacharacters in it run. Use single quotes, as in sh '... "$TOKEN" ...', so that the shell reads it from the environment.
  --> Jenkinsfile:13:45
   |
13 |                     sh "npm publish --token ${TOKEN}"
   |                                             ^^^^^^^^
   |
   = docs: https://jenkinsci.github.io/jenkins-lint/rules/secret-interpolation/

1 error. 1 finding (1 high)
No fixes available (1 hidden fix can be enabled with the `--unsafe-fixes` option).
```

## Install

```bash
pip install jenkins-lint      # or: pipx install jenkins-lint, uv tool install jenkins-lint
```

PyPI has prebuilt wheels for Linux (x86_64, aarch64, i686, armv7; glibc and
musl), macOS (x86_64, arm64) and Windows (x86_64, x86). They hold only the
`jenkins-lint` binary, which needs no Python to run. On other platforms pip
builds it from the sdist, which needs a [Rust toolchain](https://rustup.rs).

As a [pre-commit](https://pre-commit.com/) hook:

```yaml
repos:
  - repo: https://github.com/jenkinsci/jenkins-lint
    rev: vX.Y.Z  # the latest release
    hooks:
      - id: jenkins-lint
```

Documentation: https://jenkinsci.github.io/jenkins-lint/. Source and
design notes: https://github.com/jenkinsci/jenkins-lint.

## Build and run

```bash
cd crates/jenkins-lint
cargo build --release
./target/release/jenkins-lint path/to/Jenkinsfile [more files or directories...]
./target/release/jenkins-lint --output-format json Jenkinsfile
```

Exit code is `0` when no file has an error or a finding, `1` when any does,
and `2` for usage errors. Warnings do not fail the run, unless you pass `--fail-on-warning`.

`--output-format json` prints one object per file:

```json
[{"file": "Jenkinsfile", "declarative": true, "diagnostics": [
  {"line": 2, "column": 5, "end_line": 2, "end_column": 10, "severity": "error", "code": "invalid-pipeline",
   "message": "Not a valid section definition: ...", "help": "https://jenkinsci.github.io/jenkins-lint/errors/#invalid-pipeline"}],
  "findings": [], "fixed": []},
 {"file": "vars/notify.groovy", "declarative": false, "diagnostics": [], "findings": [], "fixed": []},
 {"file": "missing", "error": "No such file or directory (os error 2)"}]
```

`declarative` is `false` when the file has no `pipeline` block (a Scripted
Pipeline, a shared-library step, plain Groovy): its Groovy syntax and the
security rules were checked, but there was no Declarative structure to check.
[Coding agents](https://jenkinsci.github.io/jenkins-lint/agents/#json-output)
lists every field.

## What it checks

- **Groovy syntax**, including every string form (`'...'`, `"${...}"`,
  triple-quoted, slashy, dollar-slashy), command calls with named arguments
  (`sh script: 'ls', returnStdout: true`), trailing closures, `@Library(...) _`,
  method and class definitions.
- **Declarative structure**: required `agent` and `stages`; allowed and
  duplicate sections; each stage has exactly one of `steps`, `stages`,
  `parallel` or `matrix`; no nested `parallel`/`matrix`; `agent` forms and
  built-in agent parameters; `environment` keys and values; `options`,
  `triggers`, `parameters`, `tools`, `libraries`, `input`; `when` conditions
  and their nesting; `post` conditions; `matrix` axes and excludes; steps that
  are blocked in Declarative (`stage`, `properties`, mixed `parallel`);
  `pipeline {}` inside the block of another step (`node { pipeline { } }`).
- **Security**, in Declarative and Scripted Pipelines and shared libraries:
  secrets and pull request input interpolated into shell steps, unpinned
  libraries and images, steps of vulnerable or deprecated plugins, and more.
  See the [rules](https://jenkinsci.github.io/jenkins-lint/rules/).

## Steps and plugins

Which steps a Jenkinsfile can call, and with which parameters, depends on the
plugins of your Jenkins. These check them offline:

- `--plugins plugins.txt`: against the latest version of the plugins in your
  `plugins.txt`, from a step catalog in jenkins-lint. Every problem is a
  warning.
- `--steps jenkins-steps.json`: against a file exported once from your
  Jenkins. Exact, so a parameter Jenkins would reject is an error.

See [Checking steps offline](https://jenkinsci.github.io/jenkins-lint/steps/).

## What it cannot check

Anything else that depends on the controller:

- agent types added by plugins (reported as a warning, not an error),
- tool installations configured on the controller.

Use `jenkins-lint --remote` with your Jenkins for those.

## How close is it to the official validator?

The [pipeline-model-definition plugin](https://github.com/jenkinsci/pipeline-model-definition-plugin)
ships the test Jenkinsfiles for Jenkins's own validator. Running jenkins-lint
over them:

| | Result |
|---|---|
| Valid files with no false errors | 287 / 287 |
| Invalid files caught | 90 / 90 |
| ... with the same message as Jenkins | 90 / 90 |
| Invalid files that need plugins or a controller to judge | 33 (not counted above) |

Reproduce with:

```bash
cargo build --release
python3 scripts/corpus_check.py   # clones the plugin at a pinned commit
```

## Development

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
python3 scripts/corpus_check.py
pip install .   # builds the wheel with maturin and installs it
```

A release bumps `version` in `Cargo.toml`, and the version and the
`jenkins-lint==` pin in the root `pyproject.toml` with it:
`scripts/check_version.py` checks that they agree.

`cargo test` also lints every case in `tests/jenkins/` and compares the
result with `tests/jenkins/expected.txt`, which records what Jenkins's own
validator said about the same file and explains each known difference.
