# Checking steps offline

Which steps a Jenkinsfile can call, and with which parameters, depends on the
plugins of your Jenkins. With a steps file exported from it, jenkins-lint
checks them offline, and never connects to the controller:

```console
$ jenkins-lint --steps jenkins-steps.json Jenkinsfile
error[invalid-step-parameter]: Invalid parameter "testResultz", did you mean "testResults"?
 --> Jenkinsfile:7:23
  |
7 |                 junit testResultz: 'build/test-results/*.xml'
  |                       ^
```

## Export the steps file

An administrator runs [export-steps.groovy](export-steps.groovy) once in
**Manage Jenkins → Script Console**, and saves the output as
`jenkins-steps.json`. It only reads: the steps, their parameters, the
plugins and their versions. Commit the file next to your Jenkinsfiles, and
export it again when you update plugins.

The script needs the Script Console, so an administrator. jenkins-lint never
needs a token or access to the controller for it.

## What is checked

| | Jenkins | jenkins-lint |
|---|---|---|
| A parameter a step does not take, in a Declarative Pipeline | rejects the file | error |
| A required parameter left out, in a Declarative Pipeline | rejects the file | error |
| `sh 'a', 'b'`, or one value for a step without a single required parameter | rejects the file | error |
| A step that is not in the steps file | fails the build when it runs | warning |
| A parameter a step does not take, in Scripted code or `script { }` | warns when it runs | warning |

Errors fail the run, as they would fail the build: their words are those of
Jenkins's validator. Warnings are printed and do not change the exit code.

Unknown steps are not reported in a file that can call a shared library's
steps: files under `vars/` and `src/`, and files with `@Library`, `library`
or a `libraries` section. Methods and variables defined in the file are not
steps either, nor are symbols such as `scmGit(...)` used as values.

Not checked yet: the types of values, the parameters of nested objects such
as `usernamePassword(...)`, and the steps in `options`.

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

Or list the steps in a file of your own, and pass both files: `--steps` can
be given more than once, and the files are merged.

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
- `block` is true for steps that take a block, `via` names the step that
  runs a symbol such as `archiveArtifacts` (`step` or `wrap`), and
  `aliases` lists its other names.
