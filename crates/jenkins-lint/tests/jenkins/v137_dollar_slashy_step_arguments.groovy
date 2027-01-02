pipeline {
    agent any
    stages {
        stage('Build') {
            steps {
                sh($/echo hi/$)
                sh script: $/echo hi/$
            }
        }
    }
}
