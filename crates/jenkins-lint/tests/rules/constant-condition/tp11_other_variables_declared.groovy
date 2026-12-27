node {
    def branch = 'main'
    OTHER = 'x'
    if (env.BRANCH_NAME == 'origin/main') {
        sh 'make deploy'
    }
}
