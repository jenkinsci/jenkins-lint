# Test cases

Every pipeline whose result matters is a case here: a small file, and a line
in the `expected.txt` beside it. If a pipeline should be reported, or should
not be, add it.

| Directory | What the cases check | Who decides what is right |
|---|---|---|
| `jenkins/` | errors: Groovy syntax and the Declarative structure | Jenkins's own validator |
| `steps/` | steps and their parameters, with `--steps` | Jenkins's own validator |
| `rules/<rule-id>/` | the findings of a rule | the docs of the rule |
| `rules/<rule-id>/messages/` | the whole output for `x.groovy`, in `x.txt`: words, marked code, hints | whoever reads it |
| `rules/<rule-id>/fix/` | what `--fix` makes of `x.groovy`, in `x.fixed.groovy` | the docs of the rule |
| `warnings/<code>/` | warnings that are not rules | the docs of the warning |

`cli.rs` runs the binary: options, output formats, exit codes, the config
file, the baseline. What a rule finds belongs in a case, not in `cli.rs`.

## Kinds

The start of a case's name says what it is.

In `rules/` and `warnings/`:

| | Stands for | A problem? | Reported? |
|---|---|---|---|
| `tp` | true positive | yes | yes |
| `tn` | true negative | no | no |
| `fp` | false positive | no | yes: a known bug |
| `fn` | false negative | yes | no: a known gap |

Each rule has a `tn` case with an `ignore` comment.

In `jenkins/`:

| | Stands for |
|---|---|
| `e` | errors in a Declarative Pipeline |
| `s` | syntax errors |
| `v` | valid |
| `x` | not Declarative, so only its syntax is checked |
| `p` | depends on the plugins or the settings of the controller |

An `fn` or `fp` case fails as soon as the gap is closed. Rename it to `tp` or
`tn` then.

## expected.txt

```text
[fn01_returned_by_a_method]
# should: 6:14 high high regular CHANGE_TITLE
none

[tn01_single_quotes]
none

[tp01_title]
6:14 high high regular CHANGE_TITLE
```

In `rules/`, each line is one finding, and `none` means there is none. The top
of each file says what the words are. An `fn` case has a `# should:` line for
each finding that is missing. The top of `jenkins/expected.txt` explains its
lines.

## Adding a case

Write one file per behaviour, as short as it can be, and name it after the
behaviour. A case that needs a shared library is a directory with a
`Jenkinsfile` and `vars/`.

For `rules/` and `warnings/`, this writes what is found now to `expected.txt`
and `messages/x.txt`. Read the diff before you commit it:

```bash
UPDATE_EXPECTED=1 cargo test cases
```

For `jenkins/`, the lines come from Jenkins, not from jenkins-lint. Start one
from the root of the repository and ask it:

```bash
python3 tests/jenkins_server.py start
curl --data-urlencode jenkinsfile@x.groovy http://127.0.0.1:18080/pipeline-model-converter/validate
```

`pytest tests/ -m docker` sends every case in `jenkins/` to that Jenkins, and
fails if an answer is not the recorded one. CI runs it too.
