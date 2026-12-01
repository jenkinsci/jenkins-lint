# Security rules

Every `jenkins-lint` run also looks for ways a pipeline can be attacked or
can leak secrets. It runs offline, without Jenkins, with the same parser as
the syntax check, in the same run.

<!-- example: security -->
```console
$ jenkins-lint Jenkinsfile
high[script-injection]: CHANGE_BRANCH is the name of the pull request's branch, and Groovy puts it into branch and interpolates that into the sh script: anyone who opens a pull request chooses it, and shell syntax in it runs on the agent. Pass branch in the environment instead: withEnv(["BRANCH=${branch}"]) { sh '... "$BRANCH" ...' }.
 --> Jenkinsfile:8:58
  |
7 |                     def branch = "${env.CHANGE_BRANCH}"
  |                                   -------------------- CHANGE_BRANCH is read here, into branch
8 |                     sh "git fetch origin && git checkout ${branch}"
  |                                                          ^^^^^^^^^
  |
  = help: https://jenkinsci.github.io/jenkins-lint/rules/script-injection/

high[secret-interpolation]: PASS is a secret, and Groovy interpolates it into the sh script: the process arguments show it, and shell metacharacters in it run. Use single quotes, as in sh '... "$PASS" ...', so that the shell reads it from the environment.
  --> Jenkinsfile:11:40
   |
11 |                     sh "curl -u deploy:${PASS} https://example.com"
   |                                        ^^^^^^^
   |
   = help: https://jenkinsci.github.io/jenkins-lint/rules/secret-interpolation/

2 findings (2 high)
No fixes available (1 hidden fix can be enabled with the `--unsafe-fixes` option).
```

Give it a directory to check a whole repository, `jenkins-lint .`. It picks
every `*.groovy` under a `vars/` or `src/` directory, and the pipelines it
[finds in a directory](../usage.md#checking-a-directory).

The rules were designed in
[#65](https://github.com/jenkinsci/jenkins-lint/issues/65). To suggest a
new rule, or to report a finding that is wrong, open an issue.

## Rules

| Rule | Finds | Fix | Added |
|---|---|---|---|
| [script-injection](script-injection.md) | A pull request title, branch name, webhook payload or build parameter interpolated by Groovy into a shell step | ⚠ | 1.7.0 |
| [secret-interpolation](secret-interpolation.md) | A secret interpolated by Groovy into a shell step | ⚠ | 1.7.0 |
| [controller-execution](controller-execution.md) | Steps that run on the Jenkins controller: `agent { label 'built-in' }`, `node('master')` | ❌ | 1.7.0 |
| [unpinned-library](unpinned-library.md) | A shared library loaded from a branch: `@Library('lib@main') _` | ❌ | 1.7.0 |
| [unpinned-image](unpinned-image.md) | A container image without a tag, with `latest`, or without a digest | ❌ | 1.7.0 |
| [unrestricted-input](unrestricted-input.md) | An `input` without `submitter`, which any user may approve (pedantic) | ❌ | 1.7.0 |

Fix: ✅ a safe fix, which `--fix` makes; ⚠ an unsafe fix, which
`--fix --unsafe-fixes` makes and you review; ❌ no fix.

The first two follow a value through local variables, environment
variables, `+` and string methods to the step that runs it, the way Groovy
evaluates it.

## Choosing what to see

Every finding has a **severity**, how bad it is if it is real, and a
**confidence**, how likely it is to be real. Each finding is also shown from
one **persona** upward:

| `--persona` | Shows |
|---|---|
| `regular` (default) | Findings worth fixing |
| `pedantic` | Also lower-confidence findings and hardening advice |
| `auditor` | Everything, for a security review |

`--min-severity` and `--min-confidence` (`low`, `medium` or `high`) leave out
the rest.

## Turning off a finding

Add a comment on the finding's line, or on the line above its statement:

```groovy
// jenkins-lint: ignore[secret-interpolation] the token in this test is fake
sh "deploy --token ${TOKEN}"
```

Several rules go in one comment, separated by commas:
`ignore[secret-interpolation, script-injection]`. Text after the `]` is free.

## Turning off a rule

When a rule does not fit a repository at all, turn it off for every file with
`--ignore`:

<!-- example: ignore -->
```console
$ jenkins-lint Jenkinsfile
medium[unpinned-library]: shared is loaded from main, which looks like a branch: whoever can push to it changes what this pipeline runs, without sandbox limits if the library is trusted. Pin a tag or a commit SHA instead, as in @Library('shared@v1.4.0') _.
 --> Jenkinsfile:1:10
  |
1 | @Library('shared@main') _
  |          ^^^^^^^^^^^^^
  |
  = help: https://jenkinsci.github.io/jenkins-lint/rules/unpinned-library/

1 finding (1 medium)
$ jenkins-lint --ignore unpinned-library Jenkinsfile
```

`--ignore` takes a comma-separated list, `--ignore unpinned-library,unpinned-image`,
and can be given more than once. An unknown rule name is an error, so that a
typo does not go unnoticed. With pre-commit:

```yaml
- id: jenkins-lint
  args: [--ignore, unpinned-library]
```

## Fixing, output and exit codes

- [Fixing findings](../fixing.md): `--fix`, `--unsafe-fixes` and `--diff`.
- [Output formats](../cli.md#output-formats): concise, JSON, SARIF and GitHub annotations.
- [Exit codes](../cli.md#exit-codes).
