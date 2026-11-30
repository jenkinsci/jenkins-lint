def sources() {
    scmGit(branches: [[name: 'main']])
}

node {
    def creds = []
    creds += string(credentialsId: 'c', variable: 'V')
    checkout sources()
}
