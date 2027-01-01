# Suppressing findings

A finding can be turned off where it is, for a whole rule, for a whole file,
or for everything a repository has today. Use the narrowest one that fits.

| To turn off | Use |
|---|---|
| One finding | [`// jenkins-lint: ignore[rule]`](#one-finding) |
| A rule, in every file | [`--ignore rule`](#a-rule-in-every-file) or `rules.<rule>.disable` |
| A rule, in some files | [`rules.<rule>.ignore`](#a-rule-in-some-files) |
| A file | [`--skip pattern`](#a-file) or `skip` |
| The findings a repository has today | [A baseline](#the-findings-of-today) |

## One finding

Add a comment on the finding's line, or on the line above its statement:

```groovy
// jenkins-lint: ignore[secret-interpolation] the token in this test is fake
sh "deploy --token ${TOKEN}"
```

Several rules go in one comment, separated by commas:
`ignore[secret-interpolation, script-injection]`. Text after the `]` is free:
say why, for the next reader.

The same comment turns off the
[`invalid-step-parameter`](errors.md#invalid-step-parameter) warnings and
errors, and the [`unknown-step`](errors.md#unknown-step),
[`declarative-in-scripted`](errors.md#declarative-in-scripted),
[`step-in-noncps`](errors.md#step-in-noncps),
[`single-quoted-placeholder`](errors.md#single-quoted-placeholder),
[`single-quoted-variable`](errors.md#single-quoted-variable),
[`unknown-agent-type`](errors.md#unknown-agent-type) and
[`misspelled-name`](errors.md#misspelled-name) warnings:

```groovy
// jenkins-lint: ignore[unknown-step] buildPlugin is in our global library
buildPlugin()
```

`invalid-pipeline` errors cannot be turned off: Jenkins would refuse the file.

## A rule, in every file

When a rule does not fit a repository at all, turn it off for every file with
`--ignore`:

<!-- example: ignore -->
```console
$ jenkins-lint Jenkinsfile
medium[unpinned-library]: shared is loaded from main, which looks like a branch: whoever can push to it changes what this pipeline runs, without sandbox limits if the library is trusted. Pin a tag or a commit SHA instead, as in @Library('shared@v1.4.0') _.
 --> Jenkinsfile:1:10
  |
1 | @Library('shared@main') _
  |          ^^^^^^^^^^^^^
  |
  = docs: https://jenkinsci.github.io/jenkins-lint/rules/unpinned-library/

1 finding (1 medium)
$ jenkins-lint --ignore unpinned-library Jenkinsfile
No problems found in 1 file.
```

`--ignore` takes a comma-separated list, `--ignore unpinned-library,unpinned-image`,
and can be given more than once. An unknown rule name is an error, so that a
typo does not go unnoticed. With pre-commit:

```yaml
- id: jenkins-lint
  args: [--ignore, unpinned-library]
```

To keep it for every run, CI and pre-commit included, put it in
[`.jenkins-lint.yml`](configuration.md):

```yaml
rules:
  unpinned-library:
    disable: true
```

To see fewer findings without naming rules, use `--persona`,
`--min-severity` or `--min-confidence`: see
[Choosing what to see](rules/README.md#choosing-what-to-see).

## A rule, in some files

`rules.<rule>.ignore` in [`.jenkins-lint.yml`](configuration.md) turns a rule
off in the files that match one of its globs:

```yaml
rules:
  unpinned-image:
    ignore: ["/test/**"]
```

## A file

There is no comment that turns off a whole file. Leave it out of the check
with `--skip`, which takes a glob:

```bash
jenkins-lint --skip 'test/fixtures/*' .
```

or with `skip` in [`.jenkins-lint.yml`](configuration.md). See
[Filtering files](usage.md#filtering-files).

## The findings of today

A repository with many findings can write them to a baseline, and from then on
only new ones fail:

```bash
jenkins-lint --write-baseline .
```

See [Adopting with a baseline](baseline.md).
