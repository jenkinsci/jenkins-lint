node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        def config = [password: TOKEN, user: 'ci']
        sh "curl -u ${config.user} https://example.com"
        config.password = 'none'
        sh "curl -u ${config.password} https://example.com"
    }
}
