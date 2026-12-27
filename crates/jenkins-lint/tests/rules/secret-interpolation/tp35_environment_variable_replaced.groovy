node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        if (env.OTHER) {
            TOKEN = 'none'
        }
        sh "curl -u ${TOKEN} https://example.com"
    }
}
