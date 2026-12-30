// With def, a variable is gone at the end of its block, and a class keeps its fields.
class Client {
    def steps
    String auth

    void login(String token) {
        auth = "--token ${token}"
    }
}

node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        stage('Prepare') {
            def cmd = "deploy --token ${TOKEN}"
            echo 'ready'
        }
        new Client(steps: this).login(TOKEN)
    }
    stage('Deploy') {
        sh "deploy ${cmd} ${auth}"
    }
}
