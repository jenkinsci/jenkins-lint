node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        def defaults = [password: TOKEN]
        def config = params.CONFIG ?: defaults
        def merged = config + [user: 'ci']
        sh "curl -u ${merged.password} https://example.com"
    }
}
