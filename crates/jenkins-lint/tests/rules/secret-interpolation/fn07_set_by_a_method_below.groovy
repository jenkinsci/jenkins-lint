// A call that passes no value is not followed, so what login() sets is not known yet.
node {
    login()
    sh "deploy ${AUTH}"
}

def login() {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        AUTH = "--token ${TOKEN}"
    }
}
