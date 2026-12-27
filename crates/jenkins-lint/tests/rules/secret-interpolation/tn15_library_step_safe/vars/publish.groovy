def call(Map config) {
    sh "curl -u admin:${config.token} https://nexus.example.com"
}
