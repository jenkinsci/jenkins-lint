node {
    def out = sh(script: 'git rev-parse HEAD', returnStdut: true)
    echo out
}
