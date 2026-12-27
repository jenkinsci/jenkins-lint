def retryLogin(String password, int left) {
    if (left > 0) {
        retryLogin(password, left - 1)
    }
    sh "curl -u ${password} https://example.com"
}

node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        retryLogin(TOKEN, 3)
    }
}
