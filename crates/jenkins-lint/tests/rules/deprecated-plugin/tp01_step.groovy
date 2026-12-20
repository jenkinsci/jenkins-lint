pipeline {
    agent any
    stages {
        stage('Test') {
            steps {
                sh 'mvn verify'
            }
            post {
                always {
                    jacoco execPattern: 'target/*.exec'
                }
            }
        }
    }
}
