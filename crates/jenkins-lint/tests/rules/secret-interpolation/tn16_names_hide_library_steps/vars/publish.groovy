def call(String token) {
    sh "curl -u admin:${token} https://nexus.example.com"
}

def toProd(String token) {
    sh "curl -u admin:${token} https://nexus.example.com"
}
