# Fixing findings

`--fix` rewrites the files to fix what it can, then reports what is left.
The fix options are named and work as in
[ruff](https://docs.astral.sh/ruff/linter/#fix-safety): `--fix`,
`--unsafe-fixes`, `--show-fixes`, `--diff`, and `--no-fix`,
`--no-unsafe-fixes` and `--no-show-fixes` to turn one off. Each fix is safe
or unsafe:

- A **safe** fix keeps what the pipeline does. `--fix` makes the safe fixes.
- An **unsafe** fix can change what it does, so review it before you commit
  it. `--fix --unsafe-fixes` makes the safe and the unsafe fixes.

The fixes for script-injection and secret-interpolation are unsafe: they
quote each value for the shell, which no longer splits it into words. See
[How --fix fixes it](rules/script-injection.md#how-fix-fixes-it) for what they
change and what they leave.

`--diff` prints what the fixes would change, and changes nothing:

<!-- example: fix -->
```console
$ jenkins-lint --diff --unsafe-fixes Jenkinsfile
--- Jenkinsfile
+++ Jenkinsfile
@@ -3,9 +3,9 @@
     stages {
         stage('Build') {
             steps {
-                sh "git checkout ${env.CHANGE_BRANCH}"
+                sh 'git checkout "$CHANGE_BRANCH"'
                 withCredentials([string(credentialsId: 'npm', variable: 'TOKEN')]) {
-                    sh "npm publish --token ${TOKEN}"
+                    sh 'npm publish --token "$TOKEN"'
                 }
             }
         }
$ jenkins-lint --fix --unsafe-fixes --show-fixes --output-format concise .
Jenkinsfile:6:34: fixed: script-injection: CHANGE_BRANCH is the name of the pull request's branch, and Groovy interpolates it into the sh script: anyone who opens a pull request chooses it, and shell syntax in it runs on the agent. Read it from the environment instead: sh '... "$CHANGE_BRANCH" ...'.
Jenkinsfile:8:45: fixed: secret-interpolation: TOKEN is a secret, and Groovy interpolates it into the sh script: the process arguments show it, and shell metacharacters in it run. Use single quotes, as in sh '... "$TOKEN" ...', so that the shell reads it from the environment.
✓ Jenkinsfile: Valid
Found 2 findings (2 fixed, 0 remaining).
```

Without `--show-fixes`, `--fix` prints only the findings left and the
summary. Without `--fix`, nothing changes. A finding that `--fix` would fix
ends with `= help: [*] fixable with the --fix option`, or with
`--output-format concise` starts with `[*]`, and the last line says how
many, as ruff does:

```text
[*] 1 fixable with the `--fix` option (2 hidden fixes can be enabled with the `--unsafe-fixes` option).
```

With `--unsafe-fixes`, the unsafe fixes are marked and counted too.

The JSON report gives each finding's `fix`, with its `disposition` and
edits, and the SARIF report carries the fixes for code scanning to suggest.
