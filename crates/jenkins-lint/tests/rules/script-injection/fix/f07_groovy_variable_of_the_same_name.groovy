pipeline {
    agent any
    stages {
        stage('Prepare') {
            steps {
                script {
                    BRANCH = params.BRANCH?.trim() ?: 'main'
                }
            }
        }
        stage('Build') {
            steps {
                sh "git fetch origin ${params.BRANCH}"
            }
        }
    }
}
