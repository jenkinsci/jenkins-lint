# CLI

Every option, as `jenkins-lint --help` prints it. `jenkins-lint check` is the
same command.

<!-- example: help -->
```console
$ jenkins-lint --help
Check Jenkinsfiles offline: Groovy syntax, Declarative Pipeline structure and security. With
--remote, the files that pass are also validated by your Jenkins

Usage: jenkins-lint [check] [OPTIONS] <PATH>...

Arguments:
  <PATH>...
          Jenkinsfiles and shared library files, or directories to search. In a directory:
          Jenkinsfile and *.jenkinsfile, Jenkinsfile* and *.groovy files that contain a pipeline,
          and every *.groovy under vars/ and src/

Options:
      --output-format <FORMAT>
          Output format. sarif exits with 0 when there are findings, so that the report can be
          uploaded

          Possible values:
          - full:    Each error and finding with the code it is about, and a summary
          - concise: One line per error and finding, with a summary
          - json:    One object per file
          - sarif:   SARIF 2.1.0, for code scanning
          - github:  GitHub Actions annotations, shown on the lines of a pull request

          [default: full]

  -v, --verbose
          Say what is checked, skipped and found

  -h, --help
          Print help (see a summary with '-h')

  -V, --version
          Print version

Jenkins:
      --remote[=<URL>]
          Also validate the files that pass offline with this Jenkins, which knows its own plugins.
          Without a URL, uses JENKINS_URL, which never turns this on by itself

      --username <USER>
          Jenkins username, with --remote [env: JENKINS_USER]

      --token <TOKEN>
          Jenkins API token, with --remote [env: JENKINS_TOKEN]

      --steps <FILE>
          Check step names and parameters offline against this steps file, exported from your
          Jenkins. Can be given more than once

      --plugins <FILE>
          Check step names and parameters offline against the latest version of the plugins in this
          plugins.txt, and of the plugins they need

  -j, --jobs <N>
          Files to send to Jenkins at the same time

          [default: 8]

Fixes:
      --fix
          Apply fixes to the files

      --unsafe-fixes
          Include the fixes that can change what a pipeline does: review them

      --show-fixes
          Name each fix that --fix made

      --diff
          Print what the fixes would change, and change nothing

Rules:
      --persona <PERSONA>
          How many security findings to show

          Possible values:
          - regular:  What is worth fixing
          - pedantic: Adds lower-confidence findings and hardening advice
          - auditor:  Everything, for a security review

          [default: regular]

      --min-severity <LEVEL>
          Leave out findings below this severity

          [default: low]
          [possible values: low, medium, high]

      --min-confidence <LEVEL>
          Leave out findings below this confidence

          [default: low]
          [possible values: low, medium, high]

      --ignore <RULE>
          Turn off rules in every file, such as unpinned-library or unknown-step

Files:
      --skip <PATTERN>
          Skip the files that match this glob, such as 'vars/*.groovy'

      --include <PATTERN>
          Check only the files that match one of these globs

Baseline:
      --baseline <FILE>
          Findings in this file do not fail the run [default: .jenkins-lint-baseline.json, up to the
          Git root]

      --write-baseline
          Write the findings to the baseline file, so that only new ones fail

      --prune-baseline
          Remove the fixed findings from the baseline file, and add none

      --no-baseline
          Report the findings in the baseline too

Settings:
      --config <FILE>
          Read the settings from this file only, instead of the nearest .jenkins-lint.yml of each
          file

      --no-config
          Read no .jenkins-lint.yml

Documentation: https://jenkinsci.github.io/jenkins-lint/
```

## Output formats

- `--output-format full` (default): each error and finding with the code it
  is about, a link to the rule, and for a value that went through a variable,
  the line where it was read. In color on a terminal; `NO_COLOR` turns color
  off and `FORCE_COLOR` on. `text` is another name for it.
- `--output-format concise`: one line per error and finding, and a link to
  the rule, for tools that read lines.
- `--output-format json`: the engine's report, one object per file. Each
  finding's `related` lists the places that explain it, such as where the
  value was read, and `hint`, when there is one, what to do about it.
- `--output-format sarif`: SARIF 2.1.0, for GitHub code scanning and other tools.
  Errors that make Jenkins reject a file are results of the rule
  `invalid-pipeline`. The places that explain a finding are its
  `relatedLocations`.
  It exits with `0` even when there are findings, so that the report can be
  uploaded.
- `--output-format github`: GitHub Actions annotations, which show each error
  and finding on its line of the pull request. Errors and high findings are
  errors, warnings and medium findings warnings, and low findings notices.

## Exit codes

| Code | Meaning |
|---|---|
| `0` | No error and no finding shown, or `--output-format sarif`. With `--fix`, every finding was fixed; with `--diff`, no change |
| `1` | An error or a finding was shown, or a file could not be read. With `--fix`, a finding is left; with `--diff`, a change |
| `2` | Wrong command-line options |

## Environment variables

| Variable | Used for |
|---|---|
| `JENKINS_URL` | The server, with a bare `--remote`. It never turns remote checking on by itself |
| `JENKINS_USER`, `JENKINS_TOKEN` | Credentials for `--remote`, as `--username` and `--token` |
| `NO_COLOR`, `FORCE_COLOR` | Turn color off, or on when the output is not a terminal |

Options override the environment.
