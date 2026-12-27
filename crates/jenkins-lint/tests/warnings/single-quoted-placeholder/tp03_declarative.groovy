pipeline {
    agent any
    stages {
        stage('a') {
            steps {
                sh 'echo ${env.A} ${params.B} ${env.A}'
            }
        }
    }
}
