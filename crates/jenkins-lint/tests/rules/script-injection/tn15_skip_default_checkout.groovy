pipeline {
    agent any
    options { skipDefaultCheckout() }
    stages {
        stage('Build') {
            steps {
                script {
                    def v = readFile('version.txt').trim()
                    sh "echo ${v}"
                }
            }
        }
    }
}
