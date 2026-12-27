def curl(String login) {
    sh "curl -u ${login} https://example.com"
}

node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        sh 'curl -u ' + TOKEN + ' https://example.com'
        sh 'curl -u '.concat(TOKEN)
        sh TOKEN
        def login = TOKEN
        sh "curl -u ${login} https://example.com"
        sh 'curl -u ' + login + ' https://example.com'
        sh String.format('curl -u %s https://example.com', login)
        sh login
        curl(TOKEN)
        withEnv(["LOGIN=${TOKEN}"]) {
            sh "curl -u ${env.LOGIN} https://example.com"
        }
    }
}
