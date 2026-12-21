# Pre-commit hook

Add the hook to your `.pre-commit-config.yaml` and install. Once configured,
every commit that touches a Jenkinsfile is automatically validated.

## The hook

```yaml
# .pre-commit-config.yaml
repos:
  - repo: https://github.com/jenkinsci/jenkins-lint
    rev: vX.Y.Z  # the latest release
    hooks:
      - id: jenkins-lint
```

```bash
pip install pre-commit
pre-commit autoupdate
pre-commit install
```

Nothing else to install or configure: no credentials, no Jenkins, no Rust
toolchain. The hook checks offline with a small native engine that ships as a
prebuilt wheel, and reports errors with the same wording as Jenkins's
validator, at the line and column where they are:

```console
$ git commit -m "Update Jenkinsfile"
jenkins-lint..........................................................Failed
- hook id: jenkins-lint
- exit code: 1

error: Expected one of "steps", "stages", or "parallel" for stage "Build"
 --> Jenkinsfile:4:9
  |
4 |         stage("Build") {
  |         ^

error: Unknown stage section "step". Starting with version 0.5, steps in a stage must be in a ‘steps’ block.
 --> Jenkinsfile:5:13
  |
5 |             step {
  |             ^
```

It checks Groovy syntax and the Declarative structure: required and allowed
sections, stages, `agent`, `environment`, `options`, `triggers`, `parameters`,
`when`, `post`, `matrix` and so on. On the test files of Jenkins's own
validator it passes all 287 valid files and catches all 90 invalid ones that
do not depend on plugins. The parameters of known steps are checked against
the latest version of each plugin; [`--plugins` or `--steps`](steps.md) check
step names and parameters against yours, still offline. Tool installations
are not checked, and agent types it does not know only warn: add `--remote`
for those.

```yaml
      - id: jenkins-lint
        args: ["--plugins", "plugins.txt"]
```

## Also checking with your Jenkins

```yaml
      - id: jenkins-lint
        args: ["--remote"]
```

With `--remote`, the files that pass offline are also sent to your Jenkins.
See [Checking with your Jenkins](remote.md) for the server and credentials.

## What happens on commit

The hook checks the files named `Jenkinsfile` or `Jenkinsfile*`, `*.jenkinsfile`
and `*.groovy`, in any case, and files without an extension under a
`Jenkinsfile.d/` directory. It leaves out notes and copies such as
`Jenkinsfile.md` and `Jenkinsfile.bak`.

A valid file passes silently:

```console
$ git commit -m "Update Jenkinsfile"
jenkins-lint..........................................................Passed
```

A syntax error blocks the commit with a clear message:

```console
$ git commit -m "Update Jenkinsfile"
jenkins-lint..........................................................Failed
- hook id: jenkins-lint
- exit code: 1

error: Expected a step
  --> Jenkinsfile:11:17
   |
11 |                 test
   |                 ^
```

Fix the error and re-commit.

## Security checks

The `jenkins-lint` hook runs the [security rules](rules/README.md) too.

## Adopting on an existing repository

A [baseline](baseline.md) lets the hook pass the findings a repository
already has, and fail on new ones. The hook reads it with no change to
`.pre-commit-config.yaml`.
