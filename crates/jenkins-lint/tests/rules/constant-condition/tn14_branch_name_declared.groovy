node {
    def BRANCH_NAME = sh(returnStdout: true, script: 'git name-rev --name-only HEAD').trim()
    if (BRANCH_NAME == 'origin/main') {
        sh 'make deploy'
    }
}
