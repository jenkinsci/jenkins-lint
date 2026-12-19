node {
    sh 'make coverage'
    publishCoverage adapters: [coberturaAdapter('coverage.xml')]
    jacoco()
}
