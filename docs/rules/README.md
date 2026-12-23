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
  = docs: https://jenkinsci.github.io/jenkins-lint/rules/script-injection/

high[secret-interpolation]: PASS is a secret, and Groovy interpolates it into the sh script: the process arguments show it, and shell metacharacters in it run. Use single quotes, as in sh '... "$PASS" ...', so that the shell reads it from the environment.
  --> Jenkinsfile:11:40
   |
11 |                     sh "curl -u deploy:${PASS} https://example.com"
   |                                        ^^^^^^^
   |
   = docs: https://jenkinsci.github.io/jenkins-lint/rules/secret-interpolation/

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
| [vulnerable-plugin](vulnerable-plugin.md) | A step of a plugin with a security advisory that no release fixes, or a version in a plugins.txt with one | ❌ | 2.5.0 |
| [unpinned-library](unpinned-library.md) | A shared library loaded from a branch: `@Library('lib@main') _` | ❌ | 1.7.0 |
| [unpinned-image](unpinned-image.md) | A container image without a tag, with `latest`, or without a digest | ❌ | 1.7.0 |
| [unrestricted-input](unrestricted-input.md) | An `input` without `submitter`, which any user may approve (pedantic) | ❌ | 1.7.0 |
| [sandbox-rejected](sandbox-rejected.md) | A call that the Groovy sandbox rejects: `Jenkins.instance`, `currentBuild.rawBuild`, `new File(...)` (pedantic) | ❌ | 2.3.0 |
| [deprecated-plugin](deprecated-plugin.md) | A step of a deprecated plugin | ❌ | 2.5.0 |
| [constant-condition](constant-condition.md) | A condition that never changes: `branch 'origin/main'`, a boolean parameter compared with `'true'` (pedantic) | ❌ | 2.6.0 |
| [unhealthy-plugin](unhealthy-plugin.md) | A step of a plugin up for adoption or with a low health score (pedantic) | ❌ | 2.5.0 |

Fix: ✅ a safe fix, which `--fix` makes; ⚠ an unsafe fix, which
`--fix --unsafe-fixes` makes and you review; ❌ no fix.

The first two follow a value through local variables, environment
variables, `+` and string methods to the step that runs it, the way Groovy
evaluates it.

The plugin rules read the [Plugin Health Score](https://plugins.jenkins.io/)
of the plugin each step comes from, bundled with each release.

`constant-condition` is not about security: it finds a `when` or an `if` that
always gives the same answer, which is almost always a typo.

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

## Turning findings off

`// jenkins-lint: ignore[rule]` on a line, `--ignore rule` for every file,
`--skip` and the baseline: see [Suppressing findings](../suppression.md).

## Fixing, output and exit codes

- [Fixing findings](../fixing.md): `--fix`, `--unsafe-fixes` and `--diff`.
- [Output formats](../cli.md#output-formats): concise, JSON, SARIF and GitHub annotations.
- [Exit codes](../cli.md#exit-codes).
