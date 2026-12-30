// A method above the code that sets the variable is walked before it is set.
def publish() {
    sh "publish ${AUTH}"
}

node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        AUTH = "--token ${TOKEN}"
    }
    publish()
}
