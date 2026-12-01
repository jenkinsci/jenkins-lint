# Checking with your Jenkins

Offline checks need nothing else. `--remote` also sends the files that pass
to your Jenkins, which knows the plugins it has installed: step names and
parameters, plugin agent types and tools. Files with an offline error are
reported without a request.

```bash
jenkins-lint --remote https://ci.example.com Jenkinsfile
jenkins-lint --remote Jenkinsfile          # the URL in JENKINS_URL
```

It uses the `/pipeline-model-converter/validate` endpoint of the Pipeline
plugin, which any Jenkins with Declarative Pipeline has.

## Credentials

| Environment variable | Option | Used for |
|---|---|---|
| `JENKINS_URL` | `--remote URL` | The server, when `--remote` is given without a URL |
| `JENKINS_USER` | `--username` | Credentials, if your Jenkins asks for them |
| `JENKINS_TOKEN` | `--token` | Credentials, if your Jenkins asks for them |

Options override the environment. `JENKINS_URL` never turns remote checking on
by itself: Jenkins sets it in every build, and a lint step in a job should not
start calling the controller on its own.

- Use an API token, not your password. A user with read access is enough.
- Put the token in the environment or your CI system's secrets, never in
  `.pre-commit-config.yaml` or a script in the repository.
- Even when your Jenkins lets anonymous users validate, a token keeps that
  working when its security settings change.

## With pre-commit

```yaml
- id: jenkins-lint
  args: ["--remote"]
```

```bash
export JENKINS_URL=https://jenkins.example.com
export JENKINS_USER=your-username
export JENKINS_TOKEN=your-api-token
```

## How many requests

Files are sent 8 at a time, over connections that are kept open, and the
results are printed in the order of the files. `--jobs` (`-j`) changes how
many requests are in flight, for example to go easier on a shared controller:

```yaml
- id: jenkins-lint
  args: ["--remote", "--jobs=4"]  # --jobs=1 sends one file at a time
```

The hook runs as one process (`require_serial: true`), so `--jobs` is all the
load it puts on Jenkins. Setting `require_serial: false` would multiply it by
the number of CPUs pre-commit uses.
