// deploy(TOKEN) sets token, since region has a default value.
def deploy(String region = 'eu', String token) {
    sh "deploy --token ${token}"
}

node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        deploy(TOKEN)
    }
}
