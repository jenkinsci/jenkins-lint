# Contributing

Contributions are welcome! Here's how to get started.

## Setup

jenkins-lint is written in Rust, in `crates/jenkins-lint`. You need a
[Rust toolchain](https://rustup.rs), and Python for pre-commit and a few
scripts.

```bash
cd crates/jenkins-lint
cargo build
cargo run -- path/to/Jenkinsfile
pip install pre-commit && pre-commit install
```

Run pre-commit before submitting:

```bash
pre-commit run --all-files
```

## Testing

```bash
cd crates/jenkins-lint
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test                         # unit tests, and tests/cli.rs end to end
python3 scripts/corpus_check.py    # the official validator's test files
```

Most tests are cases: a small pipeline in `crates/jenkins-lint/tests/`, and what
should be reported for it in `expected.txt`.
[tests/README.md](crates/jenkins-lint/tests/README.md) explains the directories,
the names and how to add one. The cases in `tests/steps/` are checked with
`jenkins-steps.json`, which [docs/export-steps.groovy](docs/export-steps.groovy)
exported from a Jenkins.

`tests/` at the root holds the Python tests of the release scripts, and the
Docker integration tests, which use a real Jenkins built from
`tests/jenkins-server/`. They check `--remote`, and that this Jenkins still says
about each case in `tests/jenkins/` what `expected.txt` records:

```bash
pytest tests/ -m "not docker"
pytest tests/ -m docker            # needs Docker; builds and starts tests/jenkins-server/
```

The step catalog of `--plugins`, `crates/jenkins-lint/catalog/steps.json`,
is made by `scripts/steps_catalog.py` from the
[Pipeline Steps Reference](https://www.jenkins.io/doc/pipeline/steps/) and
the update center. The plugin health scores of the plugin rules,
`catalog/plugin-health.json`, are made by `scripts/plugin_health.py` from the
[Plugin Health Score](https://plugin-health.jenkins.io/), with the security
advisories of the update center and the versions they affect. A weekly workflow
runs both and opens a pull request when they change; they are not edited by
hand.

A change to the parser, the validator or an audit rule should also be checked
on public Jenkinsfiles. `corpus/diff.py` compares the engine with the one on
`main` on about 17,000 public files, and asks Jenkins which of them was
right. [corpus/README.md](corpus/README.md#checking-a-change) shows how.
Paste its summary under "Testing done" in the pull request.

## Reporting a wrong result

Most bugs in a linter are wrong results: an error on a file that Jenkins
accepts, a finding that is not real, or one that is missing. Open a
[Wrong result](https://github.com/jenkinsci/jenkins-lint/issues/new?template=1-wrong-result.yml)
issue with the smallest Jenkinsfile that shows it. Cut the file down until
removing anything more makes the problem go away.

The fix starts with that file as a test case: in `tests/jenkins/`, with what
Jenkins said about it in `expected.txt`, for a validation error; in
`tests/rules/<rule>/`, as a `tp` or `tn` case, for a finding. A wrong result
that is not fixed yet can be added too, as an `fn` or `fp` case.

## Adding a rule

Open a [New rule](https://github.com/jenkinsci/jenkins-lint/issues/new?template=3-new-rule.yml)
issue first, so that the rule is agreed on before the code is written. A
rule's pull request has all of this, and `cargo test` checks most of it:

- **Code**: `crates/jenkins-lint/src/rules/<rule_id>.rs`, with a `RULE` that
  is listed in `RULES` and a `check` that `find` in `rules/mod.rs` calls.
- **Cases**: `crates/jenkins-lint/tests/rules/<rule-id>/`, with at least
  three `tp` cases (true positives, which it reports) and three `tn` cases
  (true negatives, which it does not), one of them an `ignore` comment.
  `expected.txt` lists each finding, and `messages/` shows each message.
- **Fixes**, if it has any: `tests/rules/<rule-id>/fix/`, `x.groovy` and the
  `x.fixed.groovy` that `--fix` makes of it.
- **Docs**: `docs/rules/<rule-id>.md`, with the sections of the other rule
  pages (What it finds, Why it matters, How to fix it, What it does not
  report, When to ignore it, How precise it is, References), a row in the
  table of `docs/rules/README.md`, and an entry in `mkdocs.yml`.
- **Precision**: run `python3 corpus/diff.py --sample 20` and check each
  sampled finding by hand. Say in the pull request how many were real, and
  write it in "How precise it is".

A new rule shows its findings to the `pedantic` persona in its first minor
release, and moves to `regular` in a later one if its precision holds up.

## Releases

`crates/jenkins-lint` is published to PyPI as `jenkins-lint`: one wheel per
platform with the binary, and an sdist. The root `pyproject.toml` is only
for pre-commit, which installs a hook's repository from source. It has the
same version as `crates/jenkins-lint/Cargo.toml` and pins `jenkins-lint` to
it, so that a hook installs the wheel of its tag.

To release, merge the open `chore: release <version>` pull request.
`.github/workflows/release-drafter.yml` keeps it up to date after each push
to main, with the version of the release draft, which the labels of the
merged pull requests decide (`minor` or `major`, else a patch). Once it is
merged, the same workflow publishes the draft, tagged at the merge commit,
and runs `.github/workflows/release.yml` on that tag. The docs name no
version. `crates/jenkins-lint/scripts/check_version.py` checks that the
versions agree, and the release workflow runs it first.

The release workflow builds the wheels and the sdist, installs each wheel
on its platform, uploads them with the binaries and the Docker image, and
finally installs `jenkins-lint` from PyPI on Linux, macOS and Windows.
Publishing a release by hand, or running the workflow on a tag, does the
same. Pull
requests that touch `crates/` or `pyproject.toml` run the same workflow
without uploading.

To rehearse a release, run it by hand with `publish: testpypi`:

```bash
gh workflow run release.yml --ref <branch> -f publish=testpypi
```

The same jobs then upload to TestPyPI (environment `testpypi`, which needs a
TestPyPI trusted publisher) and install from there. A version is uploaded
once: a second rehearsal of the same version skips the upload.

The trusted publisher of `jenkins-lint` on PyPI and TestPyPI is: owner
`jenkinsci`, repository `jenkins-lint`, workflow `release.yml`, environment
`pypi` (or `testpypi`).

## Conventions

- Follow [Conventional Commits](https://www.conventionalcommits.org/) (`feat:`, `fix:`, `chore:`, etc.)
- Keep PRs focused — one logical change per PR.
- Update the README if your change affects usage or configuration.
