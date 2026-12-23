# Coding agents

Coding agents such as Claude Code and Codex can run jenkins-lint after they
change a Jenkinsfile and fix what it finds before they hand the change back.
It needs nothing but a sentence or two in the repository: jenkins-lint runs
offline, needs no Jenkins, and its messages say what to change.

## AGENTS.md

Most coding agents read an `AGENTS.md` at the root of the repository. Add:

```markdown
## Jenkins pipelines

After you change a Jenkinsfile or Pipeline Groovy, run:

    uvx jenkins-lint check <changed files>

Fix every error and finding until it exits 0. Don't silence findings with
`// jenkins-lint: ignore[...]` unless you are sure one is wrong, and say why.
```

Claude Code reads `CLAUDE.md` instead: put the same lines there.

## Agent skill

The [jenkins-lint skill](https://github.com/jenkinsci/jenkins-lint/blob/main/skills/jenkins-lint/SKILL.md)
tells an agent more: when to run it, how to read errors, findings and
warnings, when to use `--fix` and `--plugins`, and not to suppress findings
or write a baseline to get a clean run. The agent loads it when it works on
a Jenkinsfile.

For Claude Code:

```bash
mkdir -p .claude/skills/jenkins-lint
curl -fsSL -o .claude/skills/jenkins-lint/SKILL.md \
  https://raw.githubusercontent.com/jenkinsci/jenkins-lint/main/skills/jenkins-lint/SKILL.md
```

For [Codex](https://developers.openai.com/codex/skills) and other agents that
read `.agents/skills`:

```bash
mkdir -p .agents/skills/jenkins-lint
curl -fsSL -o .agents/skills/jenkins-lint/SKILL.md \
  https://raw.githubusercontent.com/jenkinsci/jenkins-lint/main/skills/jenkins-lint/SKILL.md
```

Commit it, so that everyone who works on the repository gets it.

## JSON output

For scripts and tools, `--output-format json` prints one array with an object
for each file checked:

```json
[
  {
    "file": "Jenkinsfile",
    "declarative": true,
    "diagnostics": [
      {
        "line": 12,
        "column": 20,
        "severity": "warning",
        "code": "single-quoted-placeholder",
        "message": "Groovy does not fill in ${env.BUILD_ID} in a single-quoted string, ..."
      }
    ],
    "findings": [
      {
        "rule": "script-injection",
        "severity": "medium",
        "confidence": "high",
        "persona": "regular",
        "message": "params.BRANCH is a build parameter, and Groovy interpolates it into the sh script: ...",
        "line": 11,
        "column": 34,
        "end_line": 11,
        "end_column": 50,
        "help": "https://jenkinsci.github.io/jenkins-lint/rules/script-injection/",
        "fix": {
          "disposition": "unsafe",
          "edits": [
            {"line": 11, "column": 20, "end_line": 11, "end_column": 51, "text": "'git checkout \"$BRANCH\"'"}
          ]
        },
        "related": []
      }
    ],
    "fixed": []
  }
]
```

| Field | Means |
|---|---|
| `file` | The path, as it was given or found |
| `declarative` | The file has a `pipeline { }` block that was checked |
| `diagnostics` | [Errors and warnings](errors.md): `line`, `column`, `severity` (`error` or `warning`), `code` and `message` |
| `findings` | Results of the [security rules](rules/README.md), below |
| `fixed` | Findings that `--fix` fixed, in the same shape |

Each finding has:

| Field | Means |
|---|---|
| `rule` | The rule id, as `--ignore` and ignore comments name it |
| `severity`, `confidence` | `high`, `medium` or `low` |
| `persona` | The least thorough [persona](rules/README.md) that shows it |
| `message` | What is wrong, and usually what to write instead |
| `line`, `column`, `end_line`, `end_column` | Where it is |
| `help` | The rule's page |
| `hint` | What to do about it, when the message doesn't say. Left out when there is none |
| `fix` | The edits that `--fix` makes, or `null`. `disposition` is `safe`, or `unsafe` for edits that need `--unsafe-fixes` |
| `related` | Other places that explain it, such as the line where a value was read, each with a `message` |

Lines and columns start at 1 and count characters. A file that can't be read
is an object with only `file` and `error`. Findings in the
[baseline](baseline.md) are left out. The exit code is the same as with other
formats: see [Exit codes](cli.md#exit-codes).
