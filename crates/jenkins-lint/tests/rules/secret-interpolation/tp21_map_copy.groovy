def deploy(Map config) {
    def params = [user: 'bob'] + config
    sh "deploy --password ${params.token}"
    def options = config ?: [:]
    sh "deploy --password ${options.token}"
}

node {
    withCredentials([string(credentialsId: 'deploy-token', variable: 'TOKEN')]) {
        deploy(token: TOKEN)
        def cfg = [token: 'none'] + [token: TOKEN]
        def copy = cfg
        sh "deploy --password ${copy.token}"
        sh "deploy ${copy}"
    }
}
