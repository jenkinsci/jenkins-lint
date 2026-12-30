# Adopting with a baseline

A repository with many findings can start with a baseline: the findings it
has today are written to `.jenkins-lint-baseline.json`, and only new ones fail.
The team fixes the old ones when it can, and no new one gets in.

```bash
jenkins-lint --write-baseline .
git add .jenkins-lint-baseline.json
```

<!-- example: baseline -->
```console
$ jenkins-lint .
high[script-injection]: CHANGE_TITLE is the pull request title, and Groovy interpolates it into the sh script: anyone who opens a pull request chooses it, and shell syntax in it runs on the agent. Read it from the environment instead: sh '... "$CHANGE_TITLE" ...'.
  --> Jenkinsfile:12:40
   |
12 |                     sh "echo Deploying ${env.CHANGE_TITLE}"
   |                                        ^^^^^^^^^^^^^^^^^^^
   |
   = docs: https://jenkinsci.github.io/jenkins-lint/rules/script-injection/

1 finding (1 high), 2 in the baseline
No fixes available (1 hidden fix can be enabled with the `--unsafe-fixes` option).
```

- A finding is known by its file, its rule and the code it is about, such as
  `${env.CHANGE_BRANCH}`, so it still matches when code moves. A new finding
  in a file of the baseline fails, unless it is the same code again.
- Errors are never in the baseline: a file Jenkins would reject always fails.
- When findings are fixed, jenkins-lint lists them. `--prune-baseline` removes
  them and adds nothing, so new findings still fail: use it from then on, and
  `--write-baseline` only to start. Both keep the entries of the files they
  did not check, and remove those of files that no longer exist.
- Moving or renaming a file makes its findings new: see
  [After moving a file](#after-moving-a-file).
- jenkins-lint reads `.jenkins-lint-baseline.json` from the current
  directory or a parent, up to the root of the Git repository.
  `--baseline FILE` reads another file, and `--no-baseline` shows every finding.
- File names in the baseline are relative to the baseline file, so it matches
  from any directory the command runs in.
- In SARIF, findings in the baseline are marked as suppressed. The JSON and
  `github` outputs leave them out.

## After moving a file

The baseline knows a finding by its file, so the old findings do not follow a
file that moves: they are new at the new path, and the run fails.

```console
$ mkdir ci && git mv Jenkinsfile ci/Jenkinsfile
$ jenkins-lint .
...
2 findings (2 high)
```

Run `jenkins-lint --write-baseline .` once: it removes the entries of the old
path and adds those of the new one. It also records any other new finding of
that run, so run it in the commit that moves the file, before other changes.

## With pre-commit

Write the baseline once and commit it, as above.

The hook reads it with no change to `.pre-commit-config.yaml`: the findings in
it pass, and a commit that adds a new one fails. After fixing some, run
`jenkins-lint --prune-baseline .` to remove them from the file.
