node {
    checkout scm
    def hash = sh(returnStdout: true, script: 'git --no-pager log -1 --pretty=format:%H')
    sh "echo ${hash}"
    def date = sh(returnStdout: true, script: 'git log -1 --format "%ci"')
    sh "echo ${date}"
    def count = sh(returnStdout: true, script: 'git rev-list --count HEAD')
    sh "echo ${count}"
    def status = sh(returnStdout: false, script: 'git log -1')
    sh "echo ${status}"
}
