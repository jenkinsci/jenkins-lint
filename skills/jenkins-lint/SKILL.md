---
name: jenkins-lint
description: Check Jenkinsfiles and Jenkins Pipeline Groovy with jenkins-lint after changing them, and fix what it reports. Use when you create or edit a Jenkinsfile, a shared library file under vars/ or src/, or a plugins.txt.
---

# jenkins-lint

jenkins-lint checks Jenkins Pipelines offline. It reports what Jenkins would
reject (Groovy syntax, Declarative structure), step parameters that don't
exist, and security problems such as a secret or a build parameter
interpolated into `sh`.

## When to run it

After you change a Jenkinsfile, a `*.groovy` file of a shared library, or a
`plugins.txt`, and before you say the work is done.

## How to run it

```sh
uvx jenkins-lint check path/to/Jenkinsfile
```

Pass the files you changed, or `.` for the whole repository. If `uvx` is not
there, use `pipx run jenkins-lint check ...`, or `jenkins-lint check ...` if it
is installed. If it says `no files to check found`, you gave it the wrong path.

If the repository has a `plugins.txt` for its Jenkins, add
`--plugins plugins.txt`. Then step names are checked too, so a misspelled
step such as `archiveArtifact` is reported, and parameters are checked
against those plugins.

Exit code `0` means no errors and no findings, `1` means there are some, `2`
means a wrong option. Warnings don't change the exit code. A
`.jenkins-lint.yml` and a `.jenkins-lint-baseline.json` in the repository are
read on their own; keep them.

## How to fix what it reports

- `error`: Jenkins would refuse to run the file. Fix these first. The text
  is Jenkins's own message.
- `high`, `medium`, `low` with a rule id, such as `high[secret-interpolation]`:
  the message says what is wrong and what to write instead. Do what it says.
  The `help:` link has the rule's page with examples.
- `warning`: fix these too. `invalid-step-parameter` names a parameter the
  step doesn't take in the latest version of its plugin. If the code was
  written for an older plugin on purpose, tell the user instead of changing
  it.
- Some findings can be fixed for you. `--diff --unsafe-fixes` shows the
  changes, `--fix` applies the safe ones, and `--fix --unsafe-fixes` all of
  them. Read an unsafe fix before you keep it: it can change what the
  pipeline does.

Run it again until it exits `0` and the warnings you can fix are gone.

## Don't

- Don't add `// jenkins-lint: ignore[rule-id]` or `--ignore` to get a clean
  run. Only do it when you are sure a finding is wrong, and tell the user why.
- Don't run `--write-baseline`. It accepts every current finding.
- Don't add `--remote`. It talks to a real Jenkins and needs credentials.

For scripts, `--output-format json` gives each finding's `rule`, `severity`,
`message`, `line`, `column`, `end_line`, `end_column`, `help`, and, when there
is one, a `hint` and the `fix` edits.
