# deprecated-plugin

A step comes from a plugin that is deprecated, according to the
[Plugin Health Score](https://plugins.jenkins.io/) of plugins.jenkins.io.

| Severity | Confidence | Persona |
|---|---|---|
| medium | high | regular |

<!-- before -->
```groovy
jacoco execPattern: 'target/*.exec'
```

<!-- after -->
```groovy
recordCoverage tools: [[parser: 'JACOCO']]
```

## What it finds

```groovy
publishCoverage adapters: [coberturaAdapter('coverage.xml')]   // publishCoverage is reported
```

A step, or `step([$class: '...'])` and `wrap([$class: '...'])`, of a plugin
whose deprecation score on plugins.jenkins.io is 0: the plugin is marked as
deprecated, its repository is archived, or the update center no longer
publishes it. The message gives the reasons, and its help the page that
says what replaces the plugin.

It is reported once per plugin and file, at the first step of the plugin.

In a `plugins.txt`, each plugin it names is checked the same way, except
those with a download URL. `# jenkins-lint: ignore[deprecated-plugin]` at the end of a line,
or on the line above, turns one off:

```text
ghprb:1.42.2 # jenkins-lint: ignore[deprecated-plugin] removed with the old jobs
```

## Why it matters

A deprecated plugin gets no fixes, security fixes included, and often stops
working with newer Jenkins versions. A Jenkinsfile that needs it holds back
upgrades of the controller, and breaks when the plugin is finally removed.
Jenkins shows deprecated plugins only to administrators, on the plugin
manager page, so the people who write the pipelines rarely see it.

## How to fix it

Move to the plugin that replaces it. The plugin's page on plugins.jenkins.io
says which: for `jacoco`, `cobertura` and `publishCoverage`, it is the
[Coverage](https://plugins.jenkins.io/coverage/) plugin's `recordCoverage`.

## What it does not report

- **A call whose closure takes parameters**, such as
  `release(pool) { dir -> ... }`: a step's body takes none, so it is a
  shared library's.
- **Steps that more than one plugin has**: the step does not tell which
  plugin is installed.
- **A method of the file with the step's name**, and methods called on an
  object, such as `helper.jacoco()`.
- **Plugins without steps**, such as UI libraries: the Jenkinsfile does not
  show them.
- **Steps defined in a shared library** under another name.

## When to ignore it

When a shared library defines a global variable with the same name as the
step, the call is the library's, not the plugin's:

```groovy
jacoco() // jenkins-lint: ignore[deprecated-plugin] our vars/jacoco.groovy
```

## How precise it is

On 17,356 public Jenkinsfiles and shared library steps from GitHub, it
reports 394 findings, most of them `jacoco`, `cobertura` and
`publishCoverage`. Together with vulnerable-plugin, a random sample of 40
findings were all calls of the plugin's step.

The scores are those of plugins.jenkins.io, from the
[Plugin Health Score](https://github.com/jenkins-infra/plugin-health-scoring)
service, bundled with each release and updated every week. A component the
service could not check (such as "Cannot determine if the repository is
archived") is not counted as a reason. A newer jenkins-lint has newer
scores.

## References

- Jenkins: [Deprecating or removing a plugin](https://www.jenkins.io/doc/developer/plugin-governance/deprecating-or-removing-plugin/)
- Jenkins: [Plugin Health Score](https://github.com/jenkins-infra/plugin-health-scoring)
