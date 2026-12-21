# constant-condition

A condition always gives the same answer, so the stage or the code behind it
never runs, or always does: a branch pattern that can never match, a boolean
parameter compared with a string, or a value that is not one of a choice
parameter's choices.

| Severity | Confidence | Persona |
|---|---|---|
| medium | high | pedantic |

<!-- before -->
```groovy
when { expression { params.DEPLOY == 'true' } }
```

<!-- after -->
```groovy
when { expression { params.DEPLOY } }
```

## What it finds

```groovy
when { branch 'origin/main' }                 // origin/main is reported
if (params.DEPLOY == 'true') { ... }          // 'true' is reported
if (params.ENV == 'production') { ... }       // 'production' is reported
```

- **A branch name with a remote.** `branch 'origin/main'`, and
  `env.BRANCH_NAME == 'origin/main'` or `'refs/heads/main'`. `BRANCH_NAME`
  is the branch name alone, `main`, and `branch` matches against it, so
  these never match. The same goes for `tag 'refs/tags/v*'`, since
  `TAG_NAME` is `v1.0`. With high confidence.
- **`branch '*/main'`**, the form a Git SCM branch specifier takes. In
  `when`, it only matches branch names with a `/` in them, such as
  `feature/main`. With medium confidence.
- **A regular expression in `branch` or `tag`.** Without
  `comparator: 'REGEXP'`, the pattern is a glob, so `release/.*` only
  matches a branch named `release/` followed by a dot and anything. It
  looks for `^`, `$`, `.+`, `\`, `(a|b)`, or `.*` after a letter or a `/`.
  With medium confidence.
- **A `booleanParam` compared with a string.** `params.DEPLOY` is a
  Boolean, and Groovy never finds a Boolean equal to the string `'true'`,
  so `params.DEPLOY == 'true'` is never true, and `!= 'false'` always is.
  The same for `params['DEPLOY']`, `.equals('true')` and
  `equals expected: 'true', actual: params.DEPLOY`. With high confidence.
- **A value that is not one of the choices** of a `choice` parameter, as in
  `params.ENV == 'production'` when the choices are `dev`, `staging` and
  `prod`. With medium confidence: another job can still pass any value, see
  [What it does not report](#what-it-does-not-report).

It reads these in `when`, also inside `allOf`, `anyOf` and `not`, in
`expression`, and in any `if`, `return` or other Groovy code.

## Why it matters

These are typos that the build never tells you about. The stage is skipped
without an error, or the `if` takes the same branch every time, and the
pipeline looks fine until someone notices that the deploy never happened, or
always did.

`BRANCH_NAME` is the name of the branch that a multibranch job builds,
without a remote, and the `branch` condition compares with it, or with
`GIT_LOCAL_BRANCH` outside multibranch jobs, which has no remote either. A
`booleanParam` is a Boolean in `params`, but a String in `env`, which is
where the habit of writing `'true'` comes from.

## How to fix it

Drop the remote:

```groovy
when { branch 'main' }
```

Test the boolean itself, or read it from `env`, where it is a string:

```groovy
when { expression { params.DEPLOY } }
when { environment name: 'DEPLOY', value: 'true' }
```

Add `comparator: 'REGEXP'` to a regular expression, or write it as a glob:

```groovy
when { branch pattern: 'release/.*', comparator: 'REGEXP' }
when { branch 'release/*' }
```

For a choice, fix the value, or add it to the choices.

## What it does not report

- **A file that sets `BRANCH_NAME` or `TAG_NAME` itself**, as in
  `environment { BRANCH_NAME = ... }`.
- **A fallback that does no harm**: `BRANCH_NAME == 'origin/main'` when the
  file also compares `BRANCH_NAME` with `'main'`, and
  `anyOf { branch 'main'; branch 'origin/main' }`.
- **Parameters it cannot see**: those declared in another file, or a choice
  whose choices Groovy computes.
- **Values set by `parameterizedCron`**: they count as choices too, since a
  scheduled build can pass any value.
- **Values passed by another job** with
  `build job: '...', parameters: [string(name: 'ENV', value: 'qa')]`. They
  skip the choices, so a value that is not one of them can still arrive.
  It cannot see those, so choice findings have medium confidence.
- **`branch` with `comparator: 'REGEXP'`**, in any case, and globs such as `v1.*` or
  `release-*`.
- **A matrix `exclude` that matches no axis value.** It is rare enough in
  public pipelines that it is not checked.

## When to ignore it

When a value that is not one of the choices comes from another job, or a
condition never matches on purpose, to turn a stage off for a while:

```groovy
// jenkins-lint: ignore[constant-condition] off until the new cluster is up
when { expression { params.ACTION == 'destroy' } }
```

## How precise it is

On 17,355 public Jenkinsfiles and shared library files from GitHub, it
reports 46 findings in 28 files with the pedantic persona. All of them were
checked by hand. The 17 branch and boolean findings, in 12 files, were all
real: the stage or the `if` never ran. Of the 29 choice findings, in 17
files, most were real typos or code copied from another pipeline with other
choices. In 2 files, the value looked deliberate: a stage turned off by
adding `-x` to the value, and a value another job passes. New rules start
at the pedantic persona.

## References

- Jenkins: [Pipeline Syntax, when](https://www.jenkins.io/doc/book/pipeline/syntax/#when)
  and [Parameters](https://www.jenkins.io/doc/book/pipeline/syntax/#parameters)
- Jenkins: [Branches and Pull Requests](https://www.jenkins.io/doc/book/pipeline/multibranch/#additional-environment-variables),
  for `BRANCH_NAME` and `TAG_NAME`
