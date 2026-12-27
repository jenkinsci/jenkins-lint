def call(String token) {
    withEnv(["NEXUS_TOKEN=${token}"]) {
        sh 'curl -u "admin:$NEXUS_TOKEN" https://nexus.example.com'
    }
}
