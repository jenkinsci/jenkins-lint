# jenkins-lint

<div class="jl-hero" markdown="0">
<p class="jl-tagline">A fast, offline linter for Jenkins. Pipelines, shared libraries, security.</p>
<p class="jl-badges">
<a href="https://pypi.org/project/jenkins-lint/"><img alt="PyPI" src="https://img.shields.io/pypi/v/jenkins-lint?color=0a7bbb"></a>
<a href="https://github.com/jenkinsci/jenkins-lint/actions/workflows/main.yml"><img alt="CI" src="https://github.com/jenkinsci/jenkins-lint/actions/workflows/main.yml/badge.svg"></a>
<a href="https://github.com/jenkinsci/jenkins-lint/blob/main/LICENSE"><img alt="License" src="https://img.shields.io/github/license/jenkinsci/jenkins-lint?color=0a7bbb"></a>
</p>
</div>

<!-- example: hero -->
```console
$ jenkins-lint Jenkinsfile
high[script-injection]: CHANGE_BRANCH is the name of the pull request's branch, and Groovy interpolates it into the sh script: anyone who opens a pull request chooses it, and shell syntax in it runs on the agent. Read it from the environment instead: sh '... "$CHANGE_BRANCH" ...'.
 --> Jenkinsfile:6:26
  |
6 |         sh "git checkout ${env.CHANGE_BRANCH}"
  |                          ^^^^^^^^^^^^^^^^^^^^
  |
  = help: https://jenkinsci.github.io/jenkins-lint/rules/script-injection/

high[secret-interpolation]: TOKEN is a secret, and Groovy interpolates it into the sh script: the process arguments show it, and shell metacharacters in it run. Use single quotes, as in sh '... "$TOKEN" ...', so that the shell reads it from the environment.
 --> Jenkinsfile:8:35
  |
8 |           sh "npm publish --token ${TOKEN}"
  |                                   ^^^^^^^^
  |
  = help: https://jenkinsci.github.io/jenkins-lint/rules/secret-interpolation/

2 findings (2 high)
No fixes available (2 hidden fixes can be enabled with the `--unsafe-fixes` option).
```

- **Offline and fast.** One Rust binary, no Jenkins, JVM or Docker. It checks
  17,470 real-world Jenkinsfiles, 3.8 million lines, in 13 seconds on one core.
- **Speaks Jenkins.** Errors come in the words of Jenkins's own validator.
  Compared with Jenkins on 17,373 public Jenkinsfiles, it missed 6 errors and
  was stricter on 11 files
  ([results](https://github.com/jenkinsci/jenkins-lint/tree/main/corpus#results)).
- **Finds what Jenkins doesn't.** Secrets and pull request input are followed
  through variables to the `sh` step that runs them. See the [rules](rules/README.md).
- **Knows your plugins.** [Step names and parameters](steps.md) are checked
  against your `plugins.txt` or your Jenkins's steps, still offline.
- **Fixes, the ruff way.** `--fix`, `--unsafe-fixes` and `--diff`, with every
  fix marked safe or unsafe.
- **Fits where you lint.** [pre-commit](pre-commit.md), [GitHub code scanning
  and annotations, Jenkins Warnings NG](ci.md), [Docker](install.md#docker), and a
  [baseline](baseline.md) for repositories with history.

## Get started

```bash
uvx jenkins-lint .            # or: pipx run jenkins-lint .
```

That checks every Jenkinsfile and shared library file here, without installing
anything. To install it: `pip install jenkins-lint`, or see [Install](install.md).

<div class="jl-cards" markdown="0">
<a class="jl-card" href="tutorial/"><b>Tutorial</b><span>From install to a check on every commit, in five minutes.</span></a>
<a class="jl-card" href="usage/"><b>Checking a repository</b><span>Directories, filters, exit codes and the baseline.</span></a>
<a class="jl-card" href="ci/"><b>Pre-commit and CI</b><span>The hook, GitHub Actions, GitLab CI and Jenkins.</span></a>
<a class="jl-card" href="rules/"><b>Security rules</b><span>What each rule finds, why it matters, how to fix it.</span></a>
</div>

## Security rules

<!-- rules -->

Formerly `jenkinsfilelint`: see [Migrating to 2.0](migrating.md).
