# CI systems

jenkins-lint is one command, so any CI system can run it. It exits with `1`
when a file has an error or a finding, which fails the job.

## GitHub Actions

Annotations show each error and finding on its line of the pull request:

```yaml
- run: pipx run jenkins-lint --output-format github .
```

Or a SARIF report, for [code scanning](https://docs.github.com/en/code-security/code-scanning),
which keeps the findings in the Security tab:

```yaml
- run: pipx run jenkins-lint --output-format sarif . > jenkins-lint.sarif
- uses: github/codeql-action/upload-sarif@v3
  with:
    sarif_file: jenkins-lint.sarif
```

`--output-format sarif` exits with `0` even when there are findings, so that
the report is uploaded.

## GitLab CI

```yaml
jenkins-lint:
  image: ghcr.io/jenkinsci/jenkins-lint:2
  script:
    - jenkins-lint .
```

## Jenkins

As a docker agent:

```groovy
pipeline {
    agent {
        docker { image 'ghcr.io/jenkinsci/jenkins-lint:2' }
    }
    stages {
        stage('Lint') {
            steps {
                sh 'jenkins-lint .'
            }
        }
    }
}
```

With the [Warnings Next Generation](https://plugins.jenkins.io/warnings-ng/)
plugin, the findings show on the build page:

```groovy
sh 'jenkins-lint --output-format sarif . > jenkins-lint.sarif'
recordIssues tool: sarif(pattern: 'jenkins-lint.sarif')
```

In a Kubernetes pod template, give the container `command: [cat]` and
`tty: true`, as for any other container.

## Anywhere else

Use the [Docker image](install.md#docker), or a [static binary](install.md#binary)
for Linux, macOS and Windows. Pin a version, such as
`ghcr.io/jenkinsci/jenkins-lint:2.4.0`, so that a new release does not change
a build under you.
