# Errors and warnings

Besides the [security rules](rules/README.md), jenkins-lint reports what
Jenkins itself would reject, step parameters that the latest version of a
plugin does not take, and with [`--plugins` or `--steps`](steps.md), steps
and parameters your plugins do not have. Errors fail the run.
Warnings are printed and do not, unless you pass `--fail-on-warning`.

| Name | Level | Reported |
|---|---|---|
| [invalid-pipeline](#invalid-pipeline) | error | Always |
| [invalid-step-parameter](#invalid-step-parameter) | warning, or error with `--steps` | Always |
| [unknown-step](#unknown-step) | warning | With `--plugins` or `--steps` |
| [declarative-in-scripted](#declarative-in-scripted) | warning | Always |
| [step-in-noncps](#step-in-noncps) | warning | Always |
| [single-quoted-placeholder](#single-quoted-placeholder) | warning | Always |
| [single-quoted-variable](#single-quoted-variable) | warning | Always |
| [unknown-agent-type](#unknown-agent-type) | warning | Always |
| [misspelled-name](#misspelled-name) | warning | Always |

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

2 errors.
```

On the test files of Jenkins's own validator, it passes all 287 valid files
and catches all 90 invalid ones that do not depend on plugins. A Scripted
Pipeline has no Declarative structure, so only its Groovy syntax gives these
errors: see [Scripted Pipelines](how-it-works.md#scripted-pipelines).

In SARIF, these errors are results of the rule `invalid-pipeline`. They cannot
be turned off, and are never in a [baseline](baseline.md): a file Jenkins
would reject always fails.

## invalid-step-parameter

A parameter that a step does not take, a required one left out, a literal
value of the wrong type, or a value for a step that takes no single value. With `--steps`, in a Declarative
Pipeline, it is an error, because Jenkins rejects the file. In Scripted code,
`script { }`, with `--plugins`, and without either, it is a warning. Without
either, see [what is checked](steps.md#without-plugins-or-steps):

<!-- example: unknown-step -->
```console
$ jenkins-lint --steps jenkins-steps.json Jenkinsfile
error[invalid-step-parameter]: Invalid parameter "testResultz", did you mean "testResults"?
 --> Jenkinsfile:7:23
  |
7 |                 junit testResultz: 'build/test-results/*.xml'
  |                       ^
  |
  = docs: https://jenkinsci.github.io/jenkins-lint/errors/#invalid-step-parameter

warning[unknown-step]: Unknown step "recordCoverage": it is not in the steps file
 --> Jenkinsfile:8:17
  |
8 |                 recordCoverage tools: []
  |                 ^
  |
  = docs: https://jenkinsci.github.io/jenkins-lint/errors/#unknown-step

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
  |
  = docs: https://jenkinsci.github.io/jenkins-lint/errors/#declarative-in-scripted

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

## step-in-noncps

A Pipeline step, such as `sh`, called in a method annotated with `@NonCPS`.
Jenkins runs `@NonCPS` methods as plain Groovy, and steps that run on an
agent, wait or take a block cannot run there. Jenkins does not fail the
build: it logs a warning, skips the rest of the method, and the call returns
the step's result instead of the method's:

```text
expected to call WorkflowScript.routeUrl but wound up catching sh; please see: https://jenkins.io/redirect/pipeline-cps-method-mismatches/
```

<!-- example: step-in-noncps -->
```console
$ jenkins-lint Jenkinsfile
warning[step-in-noncps]: sh is a Pipeline step, but routeUrl() is @NonCPS, so Jenkins does not run it as written: it logs "expected to call routeUrl but wound up catching sh", skips the rest of the method, and routeUrl() returns the step's result instead. Remove @NonCPS, or call the step outside the method.
 --> Jenkinsfile:3:15
  |
3 |     def url = sh(script: "oc get route ${route} -o jsonpath='{.spec.host}'", returnStdout: true)
  |               ^
  |
  = docs: https://jenkinsci.github.io/jenkins-lint/errors/#step-in-noncps

1 warning.
```

Here `routeUrl` returns the output of `sh`, not the URL built from it. Remove
`@NonCPS`, or call the step outside the method and pass its result in: keep
`@NonCPS` for methods that only work on values, such as parsing JSON.

It reports steps that run on an agent or wait, such as `sh`, `bat`,
`readFile`, `writeFile`, `input`, `sleep` and `build`, and steps that take a
block, such as `node`, `stage`, `dir`, `timeout`, `retry` and `parallel`. It
does not report `echo`, `error`, `properties` and other steps that act
instantly, which Jenkins runs in a `@NonCPS` method, nor a step called on an
object, such as `steps.sh` in a library class. A method or a variable of the
same name in the file turns it off for that name.

On 17,462 public Jenkinsfiles and shared library files from GitHub, it
reports 126 warnings in 23 files from 15 repositories. One per repository,
all 15 were real. Most call `sh` in a `@NonCPS` method, such as a helper
for OpenShift route URLs copied across several repositories.

## single-quoted-placeholder

A Groovy placeholder, such as `${env.GIT_COMMIT}`, `${params.TARGET}` or
`${currentBuild.result}`, in a single-quoted string passed to `sh`, `bat`,
`powershell`, `pwsh`, `echo` or `error`. Groovy fills in placeholders only in
double-quoted strings, so the step gets the text as it is. The shell of `sh`
then fails the build:

```text
/var/jenkins/workspace/app@tmp/durable-1a2b3c/script.sh: 1: Bad substitution
```

<!-- example: single-quoted-placeholder -->
```console
$ jenkins-lint Jenkinsfile
warning[single-quoted-placeholder]: Groovy does not fill in ${env.GIT_COMMIT} in a single-quoted string, so the shell gets ${env.GIT_COMMIT} as it is and fails with "Bad substitution". Use the environment variable $GIT_COMMIT, which Jenkins sets.
 --> Jenkinsfile:6:20
  |
6 |                 sh 'kubectl set image deploy/app app=registry/app:${env.GIT_COMMIT}'
  |                    ^
  |
  = docs: https://jenkinsci.github.io/jenkins-lint/errors/#single-quoted-placeholder

1 warning.
```

Jenkins sets every environment variable and build parameter in the
environment of the script, so the fix keeps the single quotes and lets the
shell read the variable: `$GIT_COMMIT` in `sh`, `%GIT_COMMIT%` in `bat`, and
`$env:GIT_COMMIT` in PowerShell. A double-quoted string would work too, but
it puts the value into the script, which
[script-injection](rules/script-injection.md) reports for values others can
set. In `echo` and `error`, which print the text, a double-quoted string is
the fix.

Only `env`, `params` and `currentBuild` are reported: `${project.version}`
in a Maven command line, `$NAME` and `${NAME}` are meant for the tool or the
shell. Other steps, such as `writeFile`, are not checked.

On 17,462 public Jenkinsfiles and shared library files from GitHub, it
reports 137 warnings in 46 files from 45 repositories. One per repository, 20
picked at random were all real: most are a `${env.X}` or `${params.X}` in an
`sh '''...'''` script.

## single-quoted-variable

An environment variable alone in single quotes in an `sh` script, such as
`'$VERSION'`. The shell expands nothing in single quotes, so the command gets
the text `$VERSION`. The build usually still passes.

<!-- example: single-quoted-variable -->
```console
$ jenkins-lint Jenkinsfile
warning[single-quoted-variable]: The shell does not expand $VERSION in single quotes, so the command gets the name, not the value. Use double quotes: "$VERSION".
 --> Jenkinsfile:9:45
  |
9 |                 sh "./deploy.sh --version '\$VERSION'"
  |                                             ^
  |
  = docs: https://jenkinsci.github.io/jenkins-lint/errors/#single-quoted-variable

1 warning.
```

Use double quotes, which keep the value one word too: `"$VERSION"`.

It is reported when the quotes hold only the variable, and the name is a
parameter that the file declares, a variable of an `environment` block,
`withEnv` or a credentials binding, or one that Jenkins sets, such as
`BUILD_NUMBER`. A longer text, such as `'version=$VERSION'`, is not reported:
some tools read the name themselves, as npm does in
`'//registry.npmjs.org/:_authToken=${NPM_TOKEN}'`. Nor are the arguments of
commands that read the text again, such as `bash -c`, `ssh`, `envsubst`, `jq`,
`sed`, `awk`, `grep`, `make` and `npm`, or scripts with a here-document.

On 17,457 public Jenkinsfiles and shared library files from GitHub, it
reports 5 warnings in 4 files. On another 66,778, it reports 11 in 9 files,
all of them real, such as `docker login -u '${NS}'` and
`git config user.email '${EMAIL}'`.

## unknown-agent-type

An agent type that is not built into Jenkins. It can be a typo, which Jenkins
rejects, or come from a plugin, such as `ecs`, so it is a warning.
If the name is one or two letters away from a built-in type, the warning
suggests that type; for a name of four letters or fewer, one letter. It
remains a warning because a plugin could provide a similarly named type:

<!-- example: unknown-agent-type -->
```console
$ jenkins-lint Jenkinsfile
warning[unknown-agent-type]: Agent type "dokcer" is not built in (built-in types: [any, docker, dockerfile, kubernetes, label, node, none]). Did you mean "docker"? Ignore this if a plugin provides it.
 --> Jenkinsfile:3:9
  |
3 |         dokcer { image 'maven:3.9' }
  |         ^
  |
  = docs: https://jenkinsci.github.io/jenkins-lint/errors/#unknown-agent-type

1 warning.
```

When a plugin provides it, turn the warning off with
`// jenkins-lint: ignore[unknown-agent-type]` on the line, or
`--ignore unknown-agent-type`. With [`--remote`](remote.md) it is not
reported: your Jenkins knows the types it has, and rejects the others.

## misspelled-name

An option, trigger, parameter or tool type that nothing is known to have, and
that is one or two letters away from one that exists. Jenkins rejects such a
name, here with `Invalid option type "timout"`, unless a plugin of your own
has it, so it is a warning:

<!-- example: misspelled-name -->
```console
$ jenkins-lint Jenkinsfile
warning[misspelled-name]: Unknown option type "timout". Did you mean "timeout"? Ignore this if a plugin provides it.
 --> Jenkinsfile:4:9
  |
4 |         timout(time: 1, unit: 'HOURS')
  |         ^
  |
  = docs: https://jenkinsci.github.io/jenkins-lint/errors/#misspelled-name

1 warning.
```

A name is known when Jenkins has it without plugins, or when the latest
version of a plugin in the catalog has a step or a symbol of that name. It is
reported when it is one or two letters away from a name Jenkins has without
plugins, one letter for a name of four letters or fewer, or one letter away
from a name in the catalog. Two letters swapped, `corn` for `cron`, count as
one. Letter case counts: `pollScm` is not `pollSCM`.
A Job DSL name, such as `stringParam`, gets the Declarative one, `string`.
Tool types are not in the catalog, so the names in `tools` are compared with
the common ones, such as `maven`, `jdk` and `nodejs`.

A name that is not close to a known one, such as `teamsNotification`, is not
reported: a plugin that is not in the catalog may have it.

On 66,777 public Jenkinsfiles from GitHub, it reports 14 warnings in 7 files,
such as `ansicolour('xterm')`, `timestamp()` and `stringParam(...)`. Jenkins
rejects each of those names.

When a plugin provides it, turn the warning off with
`// jenkins-lint: ignore[misspelled-name]` on the line, or
`--ignore misspelled-name`. With [`--remote`](remote.md) it is not
reported: your Jenkins knows the types it has, and rejects the others.
