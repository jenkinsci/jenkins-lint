@NonCPS
def changes() {
    def out = sh(script: 'git log', returnStdout: true)
    [1, 2].each { n ->
        node { echo n }
    }
    out
}

node {
    changes()
}
