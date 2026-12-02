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
