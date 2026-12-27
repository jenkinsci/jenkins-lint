pipeline {
    agent { label 'builder' }
    stages {
        stage('Build') {
            steps {
                sh 'docker build -t maven .'
            }
        }
        stage('Unknown node') {
            agent { docker { image 'maven' } }
            steps { sh 'mvn verify' }
        }
        stage('Same label') {
            agent {
                docker {
                    image 'maven'
                    label 'builder'
                    alwaysPull false
                }
            }
            steps { sh 'mvn verify' }
        }
    }
}
