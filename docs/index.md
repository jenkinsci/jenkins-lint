# jenkins-lint

<div class="jl-hero" markdown="0">
<p class="jl-tagline">A fast, offline linter for Jenkins. Pipelines, shared libraries, security.</p>
<div class="jl-start">
<div class="highlight"><pre><code>uvx jenkins-lint .</code></pre></div>
<a href="install/">Install</a>
<a href="tutorial/">Tutorial</a>
</div>
</div>

<!-- example: hero -->
```console
$ jenkins-lint Jenkinsfile
high[secret-interpolation]: TOKEN is a secret, and Groovy interpolates it into the sh script: the process arguments show it, and shell metacharacters in it run. Use single quotes, as in sh '... "$TOKEN" ...', so that the shell reads it from the environment.
 --> Jenkinsfile:7:35
  |
7 |           sh "npm publish --token ${TOKEN}"
  |                                   ^^^^^^^^
  |
  = help: https://jenkinsci.github.io/jenkins-lint/rules/secret-interpolation/

1 finding (1 high)
No fixes available (1 hidden fix can be enabled with the `--unsafe-fixes` option).
```

- **Offline and fast**<br>
  One Rust binary, no Jenkins, JVM or Docker. It checks 17,470 real-world
  Jenkinsfiles, 3.8 million lines, in 13 seconds on one core.
- **Speaks Jenkins**<br>
  Errors come in the words of Jenkins's own validator. Compared with Jenkins on
  17,373 public Jenkinsfiles, it missed 6 errors and was stricter on 11 files
  ([results](https://github.com/jenkinsci/jenkins-lint/tree/main/corpus#results)).
- **Finds what Jenkins doesn't**<br>
  Secrets and pull request input are followed through variables to the `sh`
  step that runs them. See the [rules](rules/README.md).
- **Knows your plugins**<br>
  [Step names and parameters](steps.md) are checked against your `plugins.txt`
  or your Jenkins's steps, still offline.
- **Fixes what it can**<br>
  `--fix`, `--unsafe-fixes` and `--diff`, with every fix marked safe or unsafe.
- **Fits where you lint**<br>
  [pre-commit](pre-commit.md), [GitHub code scanning and annotations, Jenkins
  Warnings NG](ci.md), [Docker](install.md#docker), [coding agents](agents.md), and a
  [baseline](baseline.md) for repositories with history.

## Get started

`uvx jenkins-lint .` checks every Jenkinsfile and shared library file here,
without installing anything. To install it: `pip install jenkins-lint`, or see
[Install](install.md).

<div class="jl-cards" markdown="0">
<a class="jl-card" href="tutorial/"><b>Tutorial</b><span>From install to a check on every commit, in five minutes.</span></a>
<a class="jl-card" href="usage/"><b>Checking a repository</b><span>Directories, filters, exit codes and the baseline.</span></a>
<a class="jl-card" href="ci/"><b>Pre-commit and CI</b><span>The hook, GitHub Actions, GitLab CI and Jenkins.</span></a>
<a class="jl-card" href="rules/"><b>Security rules</b><span>What each rule finds, why it matters, how to fix it.</span></a>
</div>

## Security rules

<!-- rules -->

Formerly `jenkinsfilelint`: see [Migrating to 2.0](migrating.md).
