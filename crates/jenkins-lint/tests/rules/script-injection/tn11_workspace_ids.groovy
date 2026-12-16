node {
    def early = readFile('version.txt').trim()
    sh "echo ${early}"

    checkout scm
    def sha = sh(script: 'git log -1 --format=%H', returnStdout: true).trim()
    def short = sh(script: "git log -n 1 --pretty=format:'%h'", returnStdout: true).trim()
    def date = sh(script: 'git show -s --format=%ct HEAD', returnStdout: true).trim()
    def count = sh(script: 'git rev-list --count HEAD', returnStdout: true).trim()
    sh "echo ${sha} ${short} ${date} ${count}"
}
