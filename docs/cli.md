# CLI

Every option, as `jenkins-lint --help` prints it. `jenkins-lint check` is the
same command.

<!-- example: help -->
```console
$ jenkins-lint --help
Check Jenkinsfiles offline: Groovy syntax, Declarative Pipeline structure and security

Usage: jenkins-lint [check] [OPTIONS] <PATH>...

Arguments:
  <PATH>...  Files or directories to check, or `-` for standard input

Options:
      --fail-on-warning         Exit with 1 on warnings too, or when no files are found
      --output-format <FORMAT>  Output format [default: full] [possible values: full, concise, json,
                                sarif, github]
  -v, --verbose                 Show what is checked, skipped and found
  -h, --help                    Print help
  -V, --version                 Print version

Jenkins:
      --remote[=<URL>]   Also validate with this Jenkins; without a URL, uses JENKINS_URL
      --username <USER>  Jenkins username, with --remote [env: JENKINS_USER]
      --token <TOKEN>    Jenkins API token, with --remote [env: JENKINS_TOKEN]
      --steps <FILE>     Check steps against a steps file exported from your Jenkins
      --plugins <FILE>   Check steps against the plugins in this plugins.txt
  -j, --jobs <N>         Files to send to Jenkins at once [default: 8]

Fixes:
      --fix           Apply fixes to the files
      --unsafe-fixes  Include fixes that can change what a pipeline does
      --show-fixes    List the fixes that were applied
      --diff          Show the fixes as a diff, without applying them

Rules:
      --persona <PERSONA>       How many security findings to show [default: regular] [possible
                                values: regular, pedantic, auditor]
      --min-severity <LEVEL>    Leave out findings below this severity [default: low] [possible
                                values: low, medium, high]
      --min-confidence <LEVEL>  Leave out findings below this confidence [default: low] [possible
                                values: low, medium, high]
      --ignore <RULE>           Rules to turn off, such as unknown-step

Files:
      --skip <PATTERN>         Skip files that match this glob
      --include <PATTERN>      Check only files that match this glob
      --stdin-filename <PATH>  Check standard input as the file with this name

Baseline:
      --baseline <FILE>  Findings in this file do not fail the run [default:
                         .jenkins-lint-baseline.json]
      --write-baseline   Write all findings to the baseline file
      --prune-baseline   Remove fixed findings from the baseline file
      --no-baseline      Ignore the baseline file

Settings:
      --config <FILE>  Use this settings file instead of .jenkins-lint.yml
      --no-config      Read no .jenkins-lint.yml

Documentation: https://jenkinsci.github.io/jenkins-lint/
```

## Output formats

- `--output-format full` (default): each error and finding with the code it
  is about, and for a value that went through a variable, the line where it
  was read. A `help` line says how to fix it when the message does not, and
  the first finding of each rule has a link to its `docs`. In color on a
  terminal; `NO_COLOR` turns color off and `FORCE_COLOR` on. `text` is another
  name for it.
- `--output-format concise`: one line per error and finding, and a link to
  the docs at the first of each rule, for tools that read lines.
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

With `--fail-on-warning`, a warning exits with `1` too, and so does a run that
finds no files to check. It cannot be used with `--diff` or
`--output-format sarif`.

## Environment variables

| Variable | Used for |
|---|---|
| `JENKINS_URL` | The server, with a bare `--remote`. It never turns remote checking on by itself |
| `JENKINS_USER`, `JENKINS_TOKEN` | Credentials for `--remote`, as `--username` and `--token` |
| `NO_COLOR`, `FORCE_COLOR` | Turn color off, or on when the output is not a terminal |

Options override the environment.
