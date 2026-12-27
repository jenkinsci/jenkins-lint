// deploy(TOKEN) sets token, not region.
def deploy(String region = 'eu', String token) {
    sh "ping ${region}.example.com"
}

node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        deploy(TOKEN)
    }
}
