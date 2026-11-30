node {
    def source = scmGit(branches: [[name: 'main']])
    checkout source
}
