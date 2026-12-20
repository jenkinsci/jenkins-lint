node {
    // jenkins-lint: ignore[unhealthy-plugin]
    xvnc {
        sh 'make ui-test'
    }
}
