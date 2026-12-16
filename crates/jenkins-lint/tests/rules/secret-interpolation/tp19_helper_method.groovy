def deploy(String pw) {
    sh "deploy --password ${pw}"
}

def publish(Map cfg) {
    sh "publish --token ${cfg.token}"
}

node {
    def upload = { String key -> sh "upload --key ${key}" }
    def login = { sh "login --token $it" }
    withCredentials([string(credentialsId: 'deploy-token', variable: 'TOKEN')]) {
        deploy(TOKEN)
        deploy(TOKEN)
        publish(token: TOKEN)
        upload(TOKEN)
        login(TOKEN)
    }
}
