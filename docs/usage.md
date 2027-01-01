# Checking a repository

## Offline, and Jenkins when you ask

Every run checks the files offline: Groovy syntax and Declarative Pipeline
structure, in milliseconds, with nothing but `pip install jenkins-lint`.
Scripted Pipelines get the same checks, except the Declarative structure:
see [Scripted Pipelines](how-it-works.md#scripted-pipelines).

`--remote` also sends the files that pass to a Jenkins server, which knows
the plugins it has installed: step names and parameters, plugin agent types
and tools. Files with an offline error are reported without a request.

Offline, the parameters of known steps are checked against the latest
version of every plugin, as warnings. [`--plugins` and `--steps`](steps.md)
check step names and parameters against your `plugins.txt` or a file
exported from your Jenkins once, still offline.

| | Offline (default) | `--plugins FILE` | `--steps FILE` | `--remote URL` |
|---|---|---|---|---|
| Needs | nothing else | your `plugins.txt` | a file exported once | a Jenkins server, and credentials if it asks for them |
| Speed | milliseconds | milliseconds | milliseconds | a network round trip per file |
| Groovy syntax and Declarative structure | ✓ | ✓ | ✓ | ✓ |
| Security rules | ✓ | ✓ | ✓ | ✓ |
| Step parameters | ✓ warnings | ✓ warnings | ✓ | ✓ |
| Step names | — | ✓ warnings | ✓ | ✓ |
| Plugin agent types and tools | — | — | — | ✓ |

Only `--remote` turns remote checking on. `JENKINS_URL` alone never does:
Jenkins sets it in every build, and a lint step in a job should not start
calling the controller by itself. A bare `--remote` uses `JENKINS_URL` as the
URL, and `JENKINS_USER` / `JENKINS_TOKEN` give the credentials.

## Running it

```bash
pip install jenkins-lint

jenkins-lint Jenkinsfile                   # offline
jenkins-lint Jenkinsfile Jenkinsfile.prod tests/Jenkinsfile
jenkins-lint .                             # every Jenkinsfile in this directory
jenkins-lint --remote https://ci.example.com Jenkinsfile
jenkins-lint --remote Jenkinsfile          # the URL in JENKINS_URL
```

A run ends with one line that sums it up, such as `No problems found in 4 files.`
or `1 error. 3 findings (1 high, 2 medium)`. The files that pass are not named:
`--verbose` names each of them, as `✓ Jenkinsfile: Valid`.

With `--verbose`, an offline run also starts by saying what it does not check:

```text
note: checking offline: step parameters are checked against the latest version of each plugin, and step names and other plugin-dependent checks are skipped. Pass --plugins, --steps or --remote to check them against your plugins.
```

## Standard input

`-` as the path checks what is piped in, such as a pipeline that is not in a
file yet:

```bash
cat Jenkinsfile | jenkins-lint -
```

It is reported as `<stdin>`. `--stdin-filename` gives it the name of the file
it is for. The [baseline](baseline.md) and the patterns of the
[config file](configuration.md) then apply as they do to that file, and a name
in `vars/` or a `plugins.txt` is checked as what it is:

```bash
jenkins-lint --stdin-filename vars/deploy.groovy - < draft.groovy
```

The file itself is not read, and need not exist. `--fix` has no file to
write here: `--diff` prints the fixes instead.

## Checking a directory

A directory is searched recursively, in every mode:

```bash
jenkins-lint .
jenkins-lint pipelines/ Jenkinsfile
```

| File | Picked |
|---|---|
| `Jenkinsfile` and `*.jenkinsfile`, in any case | Always |
| Other `Jenkinsfile*`, like `Jenkinsfile_k8s` | If it contains a pipeline or runs code |
| Extensionless names ending in `Jenkinsfile`, like `web-Jenkinsfile` (any case) | If it contains a pipeline or runs code |
| `Jenkinsfile*.txt` and `*.jenkinsfile.txt` | If it contains a pipeline |
| Files without an extension under a `Jenkinsfile.d/` directory | If it contains a pipeline or runs code |
| `*.groovy` | If it contains a pipeline |
| `*.groovy` under any `vars/` or `src/` directory | Always, but not under Maven or Gradle's `src/main/`, `src/test/` or `src/it/` |
| `plugins.txt` | If it is a list of plugins, which are checked against the [Plugin Health Score](rules/deprecated-plugin.md), and the versions it pins against [security advisories](rules/vulnerable-plugin.md) |

A file contains a pipeline when it has a `pipeline {`, `node {` or `node(` at
its top level. It runs code when a statement at its top level is a call or a
block, like `buildPlugin()` or `timeout(5) { ... }`, and not only `def` or
`class`. Comments, strings and the bodies of methods do not count, so plain
Groovy helpers are left out. So are notes and copies such as
`Jenkinsfile.md` and `Jenkinsfile.bak`.

A pipeline with any other name, like `ci/deploy.pipeline`, is not found. Pass
its path as well: `jenkins-lint . ci/deploy.pipeline`. A `.txt` file given by
name, like `docker/jenkins-plugins.txt`, is read as a plugins.txt, unless it
contains a pipeline, or is named after a Jenkinsfile and is not a list of
plugins.

Directories of tools are left out: `.git`, `.venv`, `venv`, `.tox`,
`node_modules`, `target`, `site`, `__pycache__` and the like, and `build` next
to a build file such as `build.gradle` or `pyproject.toml`. Other hidden
directories, like `.jenkins` and `.ci`, are searched. Symlinks to directories
are not followed. Files are checked in sorted order, and a file found twice is
checked once. [`--include` and `--skip`](#filtering-files) apply to the files
found.

A run that finds no files to check prints a warning and exits with `0`, or
`1` with `--fail-on-warning`. So does a run on a directory where `--include`,
`--skip` or the config file leaves out every file found, as a typo in a
pattern does. Files named one by one and skipped are not reported. When only
some of the directories have none, `--verbose` names them.

## Shared library steps

When a file calls a step of a shared library in the same project, such as
`deploy(TOKEN)` with `vars/deploy.groovy`, the
[secret-interpolation](rules/secret-interpolation.md) and
[script-injection](rules/script-injection.md) rules follow the values it
passes into the step. The library is the nearest `vars/` directory at or above
the file, up to the Git root. It is read even when only the Jenkinsfile is
checked, as in a pre-commit hook.

The same goes for a method of a class in the `src/` beside that `vars/`, or in
the nearest `src/` when there is no `vars/`:

```groovy
def git = new org.example.Git(this)
git.checkout(params.BRANCH)                  // a variable set to a new object
new org.example.Git(this).checkout(params.BRANCH)
org.example.Git.tag(this, params.TAG)        // a static method
```

A class named without its package, as in `new Git(this)` or `Git.tag(...)`, is
found when one file under `src/` has that name. What a constructor keeps in a
field is not followed.

A library from another repository, loaded with `@Library`, is not followed.

## Exit codes

The exit code is `0` when every file passes: Jenkins would accept it and it
has no security finding. It is `1` when any file has an error, a finding, or
could not be checked. Warnings do not change it, unless you pass
`--fail-on-warning`. See [Exit codes](cli.md#exit-codes) for `--fix`, `--diff` and
`--output-format sarif`.

## Security checks

Every run also checks Jenkinsfiles and shared library files for security
problems, in the same pass:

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

`jenkins-lint check` is the same command.

- The [security rules](rules/README.md) say what each finding means and how
  to fix it. [`--fix`](fixing.md) rewrites what it can.
- `--persona`, `--min-severity` and `--min-confidence` choose what to see, and
  `// jenkins-lint: ignore[rule]` or `--ignore RULE` turn findings off: see
  [Choosing what to see](rules/README.md#choosing-what-to-see) and
  [Suppressing findings](suppression.md).
- A repository with many findings can start with a [baseline](baseline.md).
- Options that a repository always wants go in a
  [`.jenkins-lint.yml`](configuration.md).

## Filtering files

`--include` checks only the files that match one of its globs, and `--skip`
leaves out the files that match its glob:

```bash
# Only Jenkinsfiles
jenkins-lint --include 'Jenkinsfile*' Jenkinsfile src/Utils.groovy

# Not the shared library
jenkins-lint --skip 'src/**' --skip 'vars/*.groovy' Jenkinsfile src/Utils.groovy
```

They work in every mode, and in the pre-commit hook:

Leave out the shared library:

```yaml
- id: jenkins-lint
  args: ["--skip=src/**", "--skip=vars/*.groovy"]
```

Check only some files:

```yaml
- id: jenkins-lint
  args: ["--include=Jenkinsfile*", "--include=pipelines/*.groovy"]
```

With both, `--include` picks the files first, and `--skip` leaves out some of them:

```yaml
- id: jenkins-lint
  args: ["--include=Jenkinsfile*", "--skip=src/**"]
```
