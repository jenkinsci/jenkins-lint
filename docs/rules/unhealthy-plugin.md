# unhealthy-plugin

A step comes from a plugin that is up for adoption, has had no release in
years, or has a health score of 60 or less, the scores that
plugins.jenkins.io shows in red.

| Severity | Confidence | Persona |
|---|---|---|
| low | high | pedantic |

<!-- before -->
```groovy
xvnc { sh 'make ui-test' }
```

<!-- after -->
```groovy
sh 'xvfb-run make ui-test'
```

## What it finds

```groovy
gatlingArchive()   // gatlingArchive is reported
```

A step, or `step([$class: '...'])` and `wrap([$class: '...'])`, of a plugin
whose [Plugin Health Score](https://plugins.jenkins.io/) is low:

- its adoption score is 0: the plugin is marked as up for adoption, its last
  release is more than 5 years old, or its last commit is more than 4 years
  after its last release
- or its total score is 60 or less

A plugin that is deprecated is reported by
[deprecated-plugin](deprecated-plugin.md) instead. It is reported once per
plugin and file, at the first step of the plugin.

In a `plugins.txt`, each plugin it names is checked the same way, except
those with a download URL. `# jenkins-lint: ignore[unhealthy-plugin]` at the end of a line,
or on the line above, turns one off:

```text
ghprb:1.42.2 # jenkins-lint: ignore[unhealthy-plugin] removed with the old jobs
```

## Why it matters

Nobody may fix the next bug or security issue of the plugin, or keep it
working with newer Jenkins versions. It is worth knowing before a pipeline
depends on it more.

## How to fix it

Look for a maintained plugin that does the same, or run the tool with a
shell step. If the plugin matters to you, consider
[adopting it](https://www.jenkins.io/doc/developer/plugin-governance/adopt-a-plugin/).

## What it does not report

- **A call whose closure takes parameters**, such as
  `release(pool) { dir -> ... }`: a step's body takes none, so it is a
  shared library's.
- **Steps that more than one plugin has**, **a method of the file with the
  step's name**, methods called on an object, and plugins without steps.

## When to ignore it

When the plugin does what you need and you accept the risk, turn the rule
off for the repository in `.jenkins-lint.yml`:

```yaml
rules:
  unhealthy-plugin:
    disable: true
```

## How precise it is

On 17,356 public Jenkinsfiles and shared library steps from GitHub, it
reports 738 findings with the pedantic persona, most of them
`copyArtifacts`, `discordSend` and `nexusArtifactUploader`.

Up for adoption does not mean unmaintained: some plugins up for adoption
still have regular releases. That is why the rule is shown from
`--persona pedantic` up. The scores are those of plugins.jenkins.io,
bundled with each release and updated every week.

## References

- Jenkins: [Adopt a plugin](https://www.jenkins.io/doc/developer/plugin-governance/adopt-a-plugin/)
- Jenkins: [Plugin Health Score](https://github.com/jenkins-infra/plugin-health-scoring)
