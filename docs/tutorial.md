# Tutorial

From install to a check that runs on every commit and in CI, in five minutes.

## Install

```bash
pip install jenkins-lint      # or: uv tool install jenkins-lint
```

Or download a [binary](install.md#binary), or use the
[Docker image](install.md#docker).

## Check a Jenkinsfile

Take a pipeline that builds pull requests, and a preview stage for them:

```groovy
pipeline {
    agent {
        docker { image 'node:latest' }
    }
    stages {
        stage('Test') {
            steps {
                sh 'npm ci && npm test'
            }
        }
        stage('Preview') {
            when { changeRequest() }
            steps {
                sh "./deploy-preview.sh ${env.CHANGE_BRANCH}"
            }
        }
    }
}
```

Jenkins accepts it. jenkins-lint finds two problems:

<!-- example: tutorial -->
```console
$ jenkins-lint Jenkinsfile
medium[unpinned-image]: node:latest is the latest tag, which changes whenever its publisher pushes: builds can break or run code nobody reviewed. Pin a version tag and a digest, as in 'node:<version>@sha256:<digest>'.
 --> Jenkinsfile:3:24
  |
3 |         docker { image 'node:latest' }
  |                        ^^^^^^^^^^^^^
  |
  = help: https://jenkinsci.github.io/jenkins-lint/rules/unpinned-image/

high[script-injection]: CHANGE_BRANCH is the name of the pull request's branch, and Groovy interpolates it into the sh script: anyone who opens a pull request chooses it, and shell syntax in it runs on the agent. Read it from the environment instead: sh '... "$CHANGE_BRANCH" ...'.
  --> Jenkinsfile:14:41
   |
14 |                 sh "./deploy-preview.sh ${env.CHANGE_BRANCH}"
   |                                         ^^^^^^^^^^^^^^^^^^^^
   |
   = help: https://jenkinsci.github.io/jenkins-lint/rules/script-injection/

2 findings (1 high, 1 medium)
No fixes available (1 hidden fix can be enabled with the `--unsafe-fixes` option).
```

Each finding has a severity and a rule, a message that says what can go
wrong and how to fix it, the code it is about, and a link to the rule's page.

The second one is the serious one. The double quotes make Groovy write the
branch name into the script before the shell runs it, and whoever opens the
pull request chooses that name.

## Fix it

`--diff` shows what a fix would change, and changes nothing. This fix is
unsafe, because quoting a value can change what the script does, so it needs
`--unsafe-fixes`:

<!-- example: tutorial -->
```console
$ jenkins-lint --diff --unsafe-fixes Jenkinsfile
--- Jenkinsfile
+++ Jenkinsfile
@@ -11,7 +11,7 @@
         stage('Preview') {
             when { changeRequest() }
             steps {
-                sh "./deploy-preview.sh ${env.CHANGE_BRANCH}"
+                sh './deploy-preview.sh "$CHANGE_BRANCH"'
             }
         }
     }
```

Single quotes leave the script to the shell, which reads the branch name
from the environment, where Jenkins put it. `--fix` makes the change:

<!-- example: tutorial -->
```console
$ jenkins-lint --fix --unsafe-fixes Jenkinsfile
medium[unpinned-image]: node:latest is the latest tag, which changes whenever its publisher pushes: builds can break or run code nobody reviewed. Pin a version tag and a digest, as in 'node:<version>@sha256:<digest>'.
 --> Jenkinsfile:3:24
  |
3 |         docker { image 'node:latest' }
  |                        ^^^^^^^^^^^^^
  |
  = help: https://jenkinsci.github.io/jenkins-lint/rules/unpinned-image/

Found 2 findings (1 fixed, 1 remaining).
```

The image has no fix: only you know which version to pin. Pin a tag and a
digest, `node:22.11.0@sha256:...`, or, if the image really must follow its
latest tag, turn the finding off on its line, and say why:

```groovy
// jenkins-lint: ignore[unpinned-image] a throwaway image for the tests
docker { image 'node:latest' }
```

See [Fixing findings](fixing.md) and [Choosing what to see](rules/README.md#choosing-what-to-see).

## Check the whole repository

```bash
jenkins-lint .
```

It finds every Jenkinsfile, the Groovy files that contain a pipeline, and the
shared library under `vars/` and `src/`: see
[Checking a directory](usage.md#checking-a-directory). A repository with many
findings can start with a [baseline](baseline.md), so that only new ones fail.

## Save the settings

Options that the repository always wants go in a `.jenkins-lint.yml` at its
root, so that CI, the hook and everyone check the same way:

```yaml
# .jenkins-lint.yml
persona: pedantic
skip: ["test/fixtures/**"]

rules:
  unpinned-image:
    ignore: ["/test/**"]
```

See [Configuration](configuration.md).

## Check before every commit

Add the hook to `.pre-commit-config.yaml`:

```yaml
repos:
  - repo: https://github.com/jenkinsci/jenkins-lint
    rev: vX.Y.Z  # the latest release
    hooks:
      - id: jenkins-lint
```

```bash
pre-commit autoupdate --repo https://github.com/jenkinsci/jenkins-lint  # sets rev to the latest release
pre-commit install
```

See [Pre-commit hook](pre-commit.md).

## Check in CI

In GitHub Actions, with the findings shown on the lines of the pull request:

```yaml
- run: pipx run jenkins-lint --output-format github .
```

See [CI systems](ci.md) for code scanning, GitLab CI and Jenkins.

## Next

- [Checking steps offline](steps.md): step names and parameters, against
  your `plugins.txt`.
- [Security rules](rules/README.md): what each rule finds and why it
  matters.
- [CLI](cli.md): every option.
