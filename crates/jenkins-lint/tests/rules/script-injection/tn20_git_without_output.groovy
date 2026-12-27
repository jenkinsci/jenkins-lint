node {
    checkout scm
    def status = sh(script: 'git status', returnStdout: true)
    sh "echo ${status}"
    def log = echo(script: 'git log -1', returnStdout: true)
    sh "echo ${log}"
    def bare = sh(script: 'git', returnStdout: true)
    sh "echo ${bare}"
    def ids = sh(script: "git log -1 --pretty '%H' | cat", returnStdout: true)
    sh "echo ${ids}"
}
