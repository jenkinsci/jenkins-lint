# How It Works

`jenkins-lint` answers one question: **"Will Jenkins accept this syntax?"**
It checks the file itself, offline, and with `--remote` also POSTs it to a
Jenkins's `/pipeline-model-converter/validate` endpoint.

- **Offline** (always): no Jenkins at all. jenkins-lint, a
  [Rust program](https://github.com/jenkinsci/jenkins-lint/tree/main/crates/jenkins-lint),
  parses the file and checks the Declarative rules itself, using the
  messages of Jenkins's validator. One run checks all files in milliseconds.
- **Remote** (`--remote URL`): the files that pass offline are then validated
  by your Jenkins server, with the URL and credentials you give.

## Scripted Pipelines

A Scripted Pipeline (`node { … }`), a shared-library `vars/*.groovy` step and
any other Groovy file without a `pipeline { … }` block are checked too:

| | Scripted Pipeline | Declarative Pipeline |
|---|---|---|
| Groovy syntax | error | error |
| Declarative structure | — | error |
| [Security rules](rules/README.md) | ✓ | ✓ |
| [Step parameters](steps.md) | warning | warning, or error with `--steps` |
| [Declarative directives](errors.md#declarative-in-scripted), such as `environment { }` | warning | — |
| [Steps in `@NonCPS` methods](errors.md#step-in-noncps) | warning | warning |
| [`${env.X}` in single quotes](errors.md#single-quoted-placeholder) | warning | warning |
| [`'$X'` in an `sh` script](errors.md#single-quoted-variable) | warning | warning |

Scripted code has no structure for Jenkins to validate: before a build, Jenkins
only compiles its Groovy, and other mistakes show up when the build runs. So a
Scripted file fails the run on a Groovy syntax error, such as an unclosed
brace, and on security findings, like any other file. With `--verbose`, a Scripted
file that passes is `✓ ci/deploy.groovy: Valid (Scripted)`: it has no Declarative
structure to check. The `--remote` endpoint only
validates Declarative Pipelines, so it does not send these files.

To keep such files from being checked at all, use
[`--skip` / `--include`](usage.md#filtering-files).
