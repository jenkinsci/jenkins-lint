# vulnerable-plugin

A step comes from a plugin with a security advisory that no release fixes
yet, according to the
[Plugin Health Score](https://plugins.jenkins.io/) of plugins.jenkins.io. Or
a plugins.txt pins a version of a plugin that has an advisory.

| Severity | Confidence | Persona |
|---|---|---|
| high | high | regular |

<!-- before -->
```groovy
openshiftBuild bldCfg: 'frontend'
```

<!-- after -->
```groovy
sh 'oc start-build frontend --follow'
```

## What it finds

```groovy
step([$class: 'GhprbPullRequestMerge'])   // GhprbPullRequestMerge is reported
```

A step, or `step([$class: '...'])` and `wrap([$class: '...'])`, of a plugin
whose security score on plugins.jenkins.io is 0: its latest release still
has a published security advisory. The message names the advisories, and
its help links to the first.

It is reported once per plugin and file, at the first step of the plugin.

In a `plugins.txt`, each plugin it names is checked the same way, except
those with a download URL. When the line pins a version, that version is
checked against the advisories of the
[update center](https://updates.jenkins.io/), which name the versions each
one affects, so an advisory that a later release fixes is reported too:

```text
git:5.2.0      # git 5.2.0 has security advisories that later releases fix (SECURITY-3675, SECURITY-3680)
git:5.11.1     # not reported
git:latest     # checked as a plugin without a version
```

`jenkins-plugin-cli` prints the same advisories when it installs the
plugins, but it still installs them and exits with 0, so a pull request that
pins an old version passes. `# jenkins-lint: ignore[vulnerable-plugin]` at
the end of a line, or on the line above, turns one off:

```text
ghprb:1.42.2 # jenkins-lint: ignore[vulnerable-plugin] removed with the old jobs
```

## Why it matters

For a step, every version of the plugin has the vulnerability, so no update
fixes it.
The advisory says what an attacker can do, often with only Overall/Read or
Item/Configure permission, and whether a workaround exists. Many such
plugins are no longer maintained, so a fix may never come.

## How to fix it

For a pinned version that a later release fixes, update the plugin to
its latest release: the help links to its releases. The advisory names the
first release that fixes it.
Otherwise, remove the plugin: replace its steps with another plugin's, or with a shell
step that runs the tool directly. If that is not possible yet, apply the
workaround the advisory gives, and limit who can configure jobs.

## What it does not report

- **A call whose closure takes parameters**, such as
  `release(pool) { dir -> ... }`: a step's body takes none, so it is a
  shared library's.
- **In a Jenkinsfile, a vulnerability fixed in a later release**: a
  Jenkinsfile does not say which version is installed. Pin the versions in a
  plugins.txt to have them checked.
- **A plugins.txt line without a version, or with `latest`, `experimental`
  or an incremental build**: it installs the latest release, so only
  advisories that no release fixes apply.
- **Steps that more than one plugin has**, **a method of the file with the
  step's name**, methods called on an object, and plugins without steps.

## When to ignore it

When a shared library defines a global variable with the same name as the
step, or when the advisory does not apply to how the controller is set up
and its administrators have decided to keep the plugin:

```groovy
// jenkins-lint: ignore[vulnerable-plugin] SECURITY-3553 needs Item/Configure, which only admins have
openshiftBuild bldCfg: 'frontend'
```

## How precise it is

On 17,356 public Jenkinsfiles and shared library steps from GitHub, it
reports 172 findings, most of them `openshiftBuild`, `rocketSend` and
`getImageVulnsFromQualys`. Together with deprecated-plugin, a random sample
of 40 findings were all calls of the plugin's step.

On 169 public plugins.txt files from GitHub, 9,604 lines pin a version.
It reports 3,938 of them, exactly the lines whose version the update
center's patterns match. Most of these files are years old.

The scores are those of plugins.jenkins.io, from the
[Plugin Health Score](https://github.com/jenkins-infra/plugin-health-scoring)
service, bundled with each release and updated every week, like the advisories of
the update center: an advisory published since the release is not known,
and one fixed since is still reported. A newer jenkins-lint has newer
scores.

## References

- Jenkins: [Security advisories](https://www.jenkins.io/security/advisories/)
- Jenkins: [Plugin Health Score](https://github.com/jenkins-infra/plugin-health-scoring)
