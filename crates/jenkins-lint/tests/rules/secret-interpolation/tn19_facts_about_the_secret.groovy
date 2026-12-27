node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        sh "echo ${TOKEN.length()} ${TOKEN.size()} ${!TOKEN} ${TOKEN == 'x'}"
        def config = [password: TOKEN]
        config = [password: 'none']
        sh "curl -u ${config.password} https://example.com"
    }
}
