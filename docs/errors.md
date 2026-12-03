# Errors and warnings

Besides the [security rules](rules/README.md), jenkins-lint reports what
Jenkins itself would reject, and with [`--plugins` or `--steps`](steps.md),
steps and parameters your plugins do not have. Errors fail the run.
Warnings are printed and do not.

| Name | Level | Reported |
|---|---|---|
| [invalid-pipeline](#invalid-pipeline) | error | Always |
| [invalid-step-parameter](#invalid-step-parameter) | error, or warning | With `--plugins` or `--steps` |
| [unknown-step](#unknown-step) | warning | With `--plugins` or `--steps` |
| [declarative-in-scripted](#declarative-in-scripted) | warning | Always |

## invalid-pipeline

A Groovy syntax error, or a Declarative Pipeline that Jenkins would refuse to
run. The message is the one Jenkins's validator gives, at the line and column
it is about:

<!-- example: errors -->
```console
$ jenkins-lint Jenkinsfile
error: Expected one of "steps", "stages", or "parallel" for stage "Build"
 --> Jenkinsfile:4:9
  |
4 |         stage('Build') {
  |         ^

error: Unknown stage section "step". Starting with version 0.5, steps in a stage must be in a ‘steps’ block.
 --> Jenkinsfile:5:13
  |
5 |             step {
  |             ^
```

On the test files of Jenkins's own validator, it passes all 287 valid files
and catches all 90 invalid ones that do not depend on plugins. A Scripted
Pipeline has no Declarative structure, so only its Groovy syntax gives these
errors: see [Scripted Pipelines](how-it-works.md#scripted-pipelines).

In SARIF, these errors are results of the rule `invalid-pipeline`. They cannot
be turned off, and are never in a [baseline](baseline.md): a file Jenkins
would reject always fails.

## invalid-step-parameter

A parameter that a step does not take, a required one left out, or a value
for a step that takes no single value. With `--steps`, in a Declarative
Pipeline, it is an error, because Jenkins rejects the file. In Scripted code,
`script { }`, and with `--plugins`, it is a warning:

<!-- example: unknown-step -->
```console
$ jenkins-lint --steps jenkins-steps.json Jenkinsfile
error[invalid-step-parameter]: Invalid parameter "testResultz", did you mean "testResults"?
 --> Jenkinsfile:7:23
  |
7 |                 junit testResultz: 'build/test-results/*.xml'
  |                       ^

warning[unknown-step]: Unknown step "publishCoverage": it is not in the steps file
 --> Jenkinsfile:8:17
  |
8 |                 publishCoverage adapters: []
  |                 ^

1 error, 1 warning.
```

## unknown-step

A step that is not in the steps file, or in the plugins of `plugins.txt`.
Jenkins fails the build when it runs it, so it is a warning.

A step from a shared library that the file does not name, such as one loaded
implicitly, is reported too. Turn it off on its line, or everywhere with
`--ignore unknown-step`: see
[Steps the file does not have](steps.md#steps-the-file-does-not-have).

## declarative-in-scripted

A Declarative directive, such as `environment { }`, `steps { }` or
`post { }`, in a file that has no `pipeline { }` block. Groovy compiles it,
but Jenkins runs it as a step, which does not exist, and fails the build
when it gets there:

```text
java.lang.NoSuchMethodError: No such DSL method 'environment' found among steps [...]
```

<!-- example: declarative-in-scripted -->
```console
$ jenkins-lint Jenkinsfile
warning[declarative-in-scripted]: environment is a Declarative Pipeline directive, but this file has no pipeline block, so Jenkins fails here with "No such DSL method 'environment'". In a Scripted Pipeline, use withEnv(['NAME=value']) { ... }.
 --> Jenkinsfile:3:9
  |
3 |         environment {
  |         ^

1 warning.
```

It reports `agent`, `environment`, `options`, `parameters`, `post`,
`stages`, `steps`, `tools`, `triggers` and `when` with a block, and names
what Scripted code uses instead:

| Declarative | Scripted |
|---|---|
| `agent { label 'x' }` | `node('x') { ... }` |
| `environment { A = '1' }` | `withEnv(['A=1']) { ... }` |
| `steps { ... }` | the steps, directly in `stage('...') { ... }` |
| `post { failure { ... } }` | `try { ... } catch (e) { ... } finally { ... }` |
| `when { branch 'main' }` | `if (env.BRANCH_NAME == 'main') { ... }` |
| `parameters { ... }` | `properties([parameters([...])])` |

It is reported only in `node { }`, in `stage('...') { }` and outside any
call, so not in Job DSL such as `job('build') { steps { } }`, nor in a
library step's own DSL such as `myPipeline { agent { } }`. It is not
reported in a file that has a `pipeline { }` block anywhere, even in a
method, nor when the file defines a method or a variable of the same name. A shared library step named like a directive, such as `vars/when.groovy`,
is the one case it cannot see: turn it off with
`// jenkins-lint: ignore[declarative-in-scripted]` on the line, or
`--ignore declarative-in-scripted`.

On 17,462 public Jenkinsfiles and shared library files from GitHub, it
reports 107 warnings in 93 files from 58 repositories. One per repository,
20 picked at random were all real: most are `environment { }` in a Scripted
stage, which Apache TVM had in its generated Jenkinsfiles and later replaced
with `withEnv`.
