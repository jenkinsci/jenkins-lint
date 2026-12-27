node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        withEnv(['AUTH=Bearer ' + TOKEN]) {
            sh "curl -H '${AUTH}' https://example.com"
        }
    }
}
