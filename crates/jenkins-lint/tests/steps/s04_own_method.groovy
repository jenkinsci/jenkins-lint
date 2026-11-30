def deploy(String env) {
    sh "deploy ${env}"
}

node {
    deploy('prod')
}
