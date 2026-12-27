node {
    checkout scm
    def subject = sh(script: 'git log -1 | head -1 --pretty=%H', returnStdout: true)
    sh "echo ${subject}"
    def branch = sh(returnStdout: true, script: 'cd app && git branch --show-current')
    sh "echo ${branch}"
}
