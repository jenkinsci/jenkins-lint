node {
    checkout scm
    def branch = sh(returnStdout: true, script: 'git -C app --no-pager log -1 --pretty=%s')
    sh "echo ${branch}"
    def subject = sh(script: 'git log -1 --format "%s"', returnStdout: true)
    sh "echo ${subject}"
}
