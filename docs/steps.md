# Checking steps offline

Which steps a Jenkinsfile can call, and with which parameters, depends on the
plugins of your Jenkins. jenkins-lint checks them offline, and never connects
to the controller, against one of:

- `--plugins plugins.txt`: the plugins you install, as listed for
  `jenkins-plugin-cli` or the Docker image. Nothing to export.
- `--steps jenkins-steps.json`: the steps of your own Jenkins, exported once
  by an administrator. Exact, so a parameter Jenkins would reject fails.

<!-- example: steps -->
```console
$ jenkins-lint --steps jenkins-steps.json Jenkinsfile
error[invalid-step-parameter]: Invalid parameter "testResultz", did you mean "testResults"?
 --> Jenkinsfile:7:23
  |
7 |                 junit testResultz: 'build/test-results/*.xml'
  |                       ^
  |
  = docs: https://jenkinsci.github.io/jenkins-lint/errors/#invalid-step-parameter

1 error.
```

## From your plugins.txt

<!-- example: steps -->
```console
$ jenkins-lint --plugins plugins.txt Jenkinsfile
warning[invalid-step-parameter]: Invalid parameter "testResultz", did you mean "testResults"? (latest junit plugin)
 --> Jenkinsfile:7:23
  |
7 |                 junit testResultz: 'build/test-results/*.xml'
  |                       ^
  |
  = docs: https://jenkinsci.github.io/jenkins-lint/errors/#invalid-step-parameter

1 warning.
```

jenkins-lint has a catalog of the steps of every plugin, from the
[Pipeline Steps Reference](https://www.jenkins.io/doc/pipeline/steps/), and
of the plugins each one needs, from the update center. It takes the steps of
the plugins in the file, of the plugins they need, and of Jenkins itself.
The catalog is updated every week, and each release of jenkins-lint has the
latest.

The catalog has the latest version of each plugin, and the versions in the
file are not used: a parameter added or removed since your version can be
wrong. So every problem `--plugins` finds is a warning, and names the plugin
it took the step from. For exact results, use `--steps`.

The file has one plugin a line, `name`, `name:version` or
`name:version:url`, with `#` comments. A file with no plugins, or a line that
is not one, such as in a `plugins.yaml`, is an error. A plugin that is not in the catalog,
such as one of your own, is named in a note: its steps are not known, so
unknown steps are not reported in that run.

`--plugins` and `--steps` cannot be used together.

### Export plugins.txt

If your Jenkins is built from a `plugins.txt`, as with the Docker image, use
that file. Otherwise, run this in **Manage Jenkins → Script Console**, and
save the output as `plugins.txt`:

```groovy
println Jenkins.instance.pluginManager.plugins.collect { "$it.shortName:$it.version" }.join('\n')
```

Or, with an administrator's
[API token](https://www.jenkins.io/doc/book/using/remote-access-api/):

```bash
curl -fsS -u "$JENKINS_USER:$JENKINS_TOKEN" \
  -g "$JENKINS_URL/pluginManager/api/json?depth=1&tree=plugins[shortName,version]" \
  | jq -r '.plugins[] | "\(.shortName):\(.version)"' | sort > plugins.txt
```

## Without --plugins or --steps

Without either, jenkins-lint checks the parameters of the steps it knows
against the latest version of every plugin in the catalog, and warns. It
catches a misspelled or made-up parameter, such as `junit testResultz:` or
`archiveArtifacts allowEmpty: true`, one that a newer version of the
plugin no longer takes, such as `recordIssues referenceJobName:`, and a
literal value of the wrong type, such as `sleep '10'` or
`timeout(time: '60')`:

```console
$ jenkins-lint Jenkinsfile
warning[invalid-step-parameter]: Invalid parameter "testResultz", did you mean "testResults"? (latest junit plugin)
 --> Jenkinsfile:7:23
  |
7 |                 junit testResultz: 'build/test-results/*.xml'
  |                       ^

1 warning.
```

Since your plugins are not known, it leaves out what it cannot be sure of:

- step names, as a step can come from a plugin or library it does not know
- required parameters left out, and a single unnamed value
- the steps of deprecated plugins, which [deprecated-plugin](rules/deprecated-plugin.md) reports
- in a shared library, or a file that loads one, a call that the step
  takes none of the parameters of: it is likely the library's own step of
  the same name

A step of another plugin or library with the same name can still be
reported. Turn it off on its line, or with `--ignore invalid-step-parameter`.

## Export the steps file

An administrator runs [export-steps.groovy](export-steps.groovy) once in
**Manage Jenkins → Script Console**, and saves the output as
`jenkins-steps.json`. It only reads: the steps, their parameters, the
plugins and their versions. Commit the file next to your Jenkinsfiles, and
export it again when you update plugins.

When the output is long to copy, `curl` with an administrator's API token
sends the script and saves the output:

```bash
curl -fsS -u "$JENKINS_USER:$JENKINS_TOKEN" \
  --data-urlencode "script@export-steps.groovy" \
  "$JENKINS_URL/scriptText" -o jenkins-steps.json
```

With `--steps`, jenkins-lint never connects to the controller: only the
export does.

## What is checked

| | Jenkins | jenkins-lint |
|---|---|---|
| A parameter a step does not take, in a Declarative Pipeline | rejects the file | error |
| A required parameter left out, in a Declarative Pipeline | rejects the file | error |
| `sh 'a', 'b'`, or one value for a step without a single required parameter | rejects the file | error |
| A step that is not in the steps file | fails the build when it runs | warning |
| A parameter a step does not take, in Scripted code or `script { }` | warns when it runs | warning |

Errors fail the run, as they would fail the build: their words are those of
Jenkins's validator. Warnings are printed and do not change the exit code,
unless you pass `--fail-on-warning`.
With `--plugins`, all of them are warnings.

Unknown steps are not reported in a file that can call a shared library's
steps: files under `vars/` and `src/`, and files with `@Library`, `library`
or a `libraries` section. Methods and variables defined in the file are not
steps either, nor are symbols such as `scmGit(...)` used as values.

Literal values are checked against the parameter types in a Declarative
Pipeline. A one-character string for a number is only reported for `sleep`,
`retry` and `timeout`: Jenkins rejects `retry('3')`, and takes
`milestone '5'`. Not checked yet: the parameters of nested objects such as
`usernamePassword(...)`, and the steps in `options`.

## Steps the file does not have

A step from a shared library loaded implicitly, which no file names, is
reported as unknown. Turn it off on its line, or for every file:

```groovy
// jenkins-lint: ignore[unknown-step] buildPlugin is in our global library
buildPlugin()
```

```console
jenkins-lint --steps jenkins-steps.json --ignore unknown-step .
```

With `--steps`, you can also list the steps in a file of your own, and pass
both files: `--steps` can be given more than once, and the files are merged.

```json
{
  "format": "jenkins-lint-steps",
  "version": 1,
  "steps": [{ "name": "buildPlugin" }]
}
```

A step with no `params` is known by its name, and its parameters are not
checked.

## The file format

```json
{
  "format": "jenkins-lint-steps",
  "version": 1,
  "jenkins": "2.580.3",
  "plugins": { "workflow-durable-task-step": "1479.v56e587f413a_7" },
  "globals": ["currentBuild", "docker", "env", "params", "pipeline", "scm"],
  "steps": [
    {
      "name": "sh",
      "plugin": "workflow-durable-task-step",
      "params": {
        "script": { "type": "string", "required": true },
        "returnStdout": { "type": "boolean" }
      }
    }
  ]
}
```

- `format` and `version` are required. Version 1 only ever gains fields:
  jenkins-lint ignores the fields it does not know, and a file of a newer
  version asks for a newer jenkins-lint.
- `type` is one of `string`, `boolean`, `integer`, `number`, `enum` (with
  `values`), `list` (with `of`), `object` (with `class`, and `params` two
  levels deep), `choice` (with `of`, the symbols it takes) and `unknown`.
- `dependencies`, in the catalog of `--plugins`, maps each plugin to the
  plugins it needs, and `symbols` lists the symbols of every plugin, such as
  `scmGit`, which code can build as values.
- `block` is true for steps that take a block, `via` names the step that
  runs a symbol such as `archiveArtifacts` (`step` or `wrap`), and
  `aliases` lists its other names.
