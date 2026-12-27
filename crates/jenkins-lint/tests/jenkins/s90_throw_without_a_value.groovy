pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    if (params.A) throw else sh 'make'
                }
            }
        }
    }
}
