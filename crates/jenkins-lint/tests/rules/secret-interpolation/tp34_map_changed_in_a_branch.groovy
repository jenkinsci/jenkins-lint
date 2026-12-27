node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        def config = [user: 'ci']
        if (env.TOKEN_FIRST) {
            config.password = TOKEN
        } else {
            config.password = 'none'
        }
        sh "curl -u ${config.password} https://example.com"
        def header = [text: 'Bearer ']
        header.text += TOKEN
        sh "curl -H '${header.text}' https://example.com"
        def either
        if (env.TOKEN_FIRST) {
            either = TOKEN
        } else {
            either = [password: 'none']
        }
        sh "curl -u ${either} https://example.com"
        if (env.TOKEN_FIRST) {
            either = [password: 'none']
        } else {
            either = TOKEN
        }
        sh "curl -u ${either} https://example.com"
    }
}
