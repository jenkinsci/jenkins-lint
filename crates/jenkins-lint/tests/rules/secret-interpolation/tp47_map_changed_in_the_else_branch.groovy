node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        def config = [user: 'ci']
        if (env.ANONYMOUS) {
            config.password = 'none'
        } else {
            config.password = TOKEN
        }
        sh "curl -u ${config.password} https://example.com"
    }
}
