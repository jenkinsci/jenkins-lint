# sandbox-rejected

A call that the Groovy sandbox rejects, such as `Jenkins.instance`,
`currentBuild.rawBuild` or `new File(...)`. The build fails with "Scripts
not permitted to use ..." until an administrator approves it, and approving
it gives anyone who can change the Jenkinsfile the same access to the
controller.

| Severity | Confidence | Persona |
|---|---|---|
| medium | high | pedantic |

<!-- before -->
```groovy
def version = new File("${env.WORKSPACE}/VERSION").text
```

<!-- after -->
```groovy
def version = readFile('VERSION')
```

## What it finds

```groovy
node {
    def job = Jenkins.instance.getItemByFullName('deploy')   // Jenkins.instance is reported
    def log = currentBuild.rawBuild.getLog(100)              // currentBuild.rawBuild is reported
    def home = System.getenv('HOME')                         // System.getenv() is reported
}
```

It finds the calls on the script-security
[blacklist](https://github.com/jenkinsci/script-security-plugin/blob/master/src/main/resources/org/jenkinsci/plugins/scriptsecurity/sandbox/whitelists/blacklist),
and other ways to reach the Jenkins instance:

- Jenkins itself: `Jenkins.instance`, `Jenkins.getInstance()`, `Jenkins.get()`,
  `Jenkins.instanceOrNull`, `Jenkins.getInstanceOrNull()`, `Hudson.instance`, and
  their full names such as `jenkins.model.Jenkins.instance`
- the build behind `currentBuild` or a `build` step's result: `.rawBuild`,
  `.getRawBuild()`
- the controller's files: `new File(...)`, `new FileReader(...)`,
  `new FileWriter(...)`, `new FileInputStream(...)`,
  `new FileOutputStream(...)`, `File.createTempFile(...)`, `File.listRoots()`
- the Jenkins process: `System.getenv()`, `System.getProperty()`,
  `System.exit()`, `System.out`, `System.err`, `Runtime.getRuntime()`
- commands run by Groovy: `'ls -l'.execute()`, `['git', 'status'].execute()`

They are found in Scripted and Declarative Pipelines, in `@NonCPS`
methods, and in files that a pipeline `load`s, which run in the sandbox
too.

## Why it matters

Jenkins runs every Jenkinsfile that it reads from SCM in the
[script-security sandbox](https://www.jenkins.io/doc/book/managing/script-approval/).
A call outside its allowlist stops the build:

```text
org.jenkinsci.plugins.scriptsecurity.sandbox.RejectedAccessException:
Scripts not permitted to use staticMethod jenkins.model.Jenkins getInstance
```

An administrator can approve it on the In-process Script Approval page,
which warns that these signatures are dangerous. Once approved, the call is
allowed in every pipeline, and anyone who can push a Jenkinsfile can use it.
`Jenkins.instance` and `rawBuild` reach the whole controller: its jobs,
credentials and configuration. `new File` and `System.getenv` read the
controller, not the agent, so they also give the wrong answer:
`new File("${env.WORKSPACE}/VERSION")` looks for the file on the
controller's disk, where the workspace usually is not.

## How to fix it

Use the steps and objects that Pipeline gives:

| Instead of | Use |
|---|---|
| `new File('x').text` | `readFile 'x'` |
| `new File('x').write(text)` | `writeFile file: 'x', text: text` |
| `new File('x').exists()` | `fileExists 'x'` |
| `System.getenv('HOME')` | `env.HOME` |
| `System.out.println('x')` | `echo 'x'` |
| `'git rev-parse HEAD'.execute().text` | `sh(script: 'git rev-parse HEAD', returnStdout: true)` |
| `currentBuild.rawBuild.getCauses()` | `currentBuild.getBuildCauses()` |
| `currentBuild.rawBuild.result` | `currentBuild.result`, `currentBuild.currentResult` |
| `currentBuild.rawBuild.changeSets` | `currentBuild.changeSets` |
| `Jenkins.instance...` | A step or plugin that does it, or a trusted shared library |

Code that really needs the Jenkins API belongs in a shared library that the
administrator configures as trusted: it runs outside the sandbox, and only
the people who can change the library can change what it does.

## What it does not report

- **Shared library files**, under `vars/` or `src/`: libraries configured
  globally are trusted and run outside the sandbox.
- **Calls that are allowed**, such as `new URL(...)`, `currentBuild.result`
  or `currentBuild.getBuildCauses()`.
- **`execute()` on a variable**: it may be another class's method. Only
  `execute()` on a string or a list is reported.
- **`new File(...)` when the file imports another `File` class.**
- **The value of a `return` statement**, such as
  `return Jenkins.instance.getItem('x')`: the parser does not keep it yet.
- **Methods of classes defined in the Jenkinsfile**.

## When to ignore it

When an administrator has approved the call on purpose, on a controller
where only trusted people can change the Jenkinsfile:

```groovy
// jenkins-lint: ignore[sandbox-rejected] approved on our controller
def job = Jenkins.instance.getItemByFullName('deploy')
```

## How precise it is

On 17,462 public Jenkinsfiles and shared library files from GitHub, it
reports 487 findings in 308 files from 247 repositories with the pedantic
persona, and none in shared library files. In a random sample of 20, all
were calls that the sandbox rejects: 7 `rawBuild`, 6 `new File`, 5
`Jenkins.instance`, one `System.getProperty` and one `.execute()`. New rules start at the pedantic persona.

## References

- Jenkins: [In-process Script Approval](https://www.jenkins.io/doc/book/managing/script-approval/)
- Jenkins: [Pipeline best practices](https://www.jenkins.io/doc/book/pipeline/pipeline-best-practices/)
- script-security: [blacklist](https://github.com/jenkinsci/script-security-plugin/blob/master/src/main/resources/org/jenkinsci/plugins/scriptsecurity/sandbox/whitelists/blacklist)
