def call(token) {
    sh "curl -u ${token} https://example.com"
}
