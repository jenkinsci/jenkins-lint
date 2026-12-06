# Configuration

Settings that a repository always wants go in a `.jenkins-lint.yml`, so that
CI, the pre-commit hook and every developer check the same way. Everything in
it is optional, and without one jenkins-lint works as before.

```yaml
# .jenkins-lint.yml
persona: pedantic
min-severity: medium

skip: ["test/fixtures/**"]
steps: [ci/jenkins-steps.json]
baseline: .jenkins-lint-baseline.json

rules:
  unpinned-library:
    disable: true
  unpinned-image:
    ignore: ["/test/**", "vars/*.groovy"]
```

With it, the command line stays short:

<!-- example: config -->
```console
$ jenkins-lint --output-format concise .
Jenkinsfile:4:28: medium: unpinned-image: maven has no tag, so a docker agent pulls maven:latest, which changes whenever its publisher pushes: builds can break or run code nobody reviewed. Pin a version tag and a digest, as in 'maven:<version>@sha256:<digest>'.
  help: https://jenkinsci.github.io/jenkins-lint/rules/unpinned-image/
✓ test/Jenkinsfile: Valid
1 finding (1 medium)
```

## Settings

The keys have the names of the [options](cli.md) they stand for.

| Key | Value | Same as |
|---|---|---|
| `persona` | `regular`, `pedantic` or `auditor` | `--persona` |
| `min-severity` | `low`, `medium` or `high` | `--min-severity` |
| `min-confidence` | `low`, `medium` or `high` | `--min-confidence` |
| `include` | list of globs | `--include` |
| `skip` | list of globs | `--skip` |
| `steps` | list of steps files | `--steps` |
| `plugins` | a plugins.txt | `--plugins` |
| `baseline` | a baseline file | `--baseline` |
| `rules.<rule>.disable` | `true` or `false` | `--ignore <rule>` |
| `rules.<rule>.ignore` | list of globs | |

`rules.<rule>.disable: true` turns a rule off in every file of the
repository. `rules.<rule>.ignore` turns it off in the files that match one of
its globs. `<rule>` is any rule that `--ignore` takes: a
[security rule](rules/README.md), or a code of the
[errors and warnings](errors.md) such as `unknown-step`.

To turn off a single finding, use a
[`// jenkins-lint: ignore[rule]` comment](suppression.md#one-finding) on its
line, and for the findings a repository has today, a
[baseline](baseline.md): unlike a line number in a config file, both follow
the code when it moves.

Some options are not settings, because they are a choice for one run, not for
the repository: `--fix`, `--diff`, `--output-format`, `--write-baseline`,
`--verbose`, and `--remote` with its credentials.

## Paths and globs

Paths in the file are relative to the directory of the file, wherever
jenkins-lint runs. Globs work as for [`--skip`](usage.md#filtering-files):
`vars/*.groovy` matches a `vars/` directory at any depth, `*` and `?` stay
within a directory, and `**` matches any number of directories. A glob that
starts with `/` starts at the directory of the file: `/test/**` is the
`test/` directory next to `.jenkins-lint.yml`, not `sub/test/`.

## Which file applies

Each file checked uses the nearest `.jenkins-lint.yml` (or
`.jenkins-lint.yaml`) in its directory or above, up to the Git root. The
nearest one is used alone: settings are not merged from the ones above it. So
a project in a subdirectory can have its own, and the result for a file is the
same wherever jenkins-lint runs and however the file is named.

- `--config FILE` uses that file for every file checked, instead.
  Its globs match a file outside its directory by the path as given on the
  command line.
- `--no-config` uses none.
- `-v` says which files are used, which rules they turn off, and which
  `ignore` globs match no file checked.

## The command line wins

An option given on the command line wins over the file: `--persona`,
`--min-severity`, `--min-confidence`, `--baseline`, and `--steps` or
`--plugins`, which replace the file's `steps` or `plugins`. `--ignore`,
`--skip` and `--include` add to the file's lists.

## Mistakes are errors

A key, rule or value that jenkins-lint does not know stops the run with exit
code `2` and says where it is, so that a typo never turns a setting off
without anyone noticing:

```console
$ jenkins-lint .
error: .jenkins-lint.yml:3:3: unknown rule `unpined-image`; did you mean `unpinned-image`?
```

The file is YAML 1.2: `yes`, `no`, `on` and `off` are not booleans, so
`disable: yes` is an error. Write `true` or `false`. A key given twice is an
error too.
