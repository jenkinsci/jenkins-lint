node {
    withCredentials([string(credentialsId: 'api', variable: 'TOKEN')]) {
        sh "curl -H 'Authorization: Bearer ${TOKEN}' https://example.com"
        sh "curl -H \"Authorization: Bearer ${TOKEN}\" https://example.com"
        sh "ssh deploy@example.com 'TOKEN=${TOKEN} ./deploy.sh'"
    }
}
