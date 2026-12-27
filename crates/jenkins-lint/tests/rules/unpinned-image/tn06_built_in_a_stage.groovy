pipeline {
    agent none
    stages {
        stage('Image') {
            agent any
            steps {
                sh 'docker build -t my-tools .'
            }
        }
        stage('Test') {
            agent { docker { image 'my-tools' } }
            steps {
                sh 'make test'
            }
        }
    }
}
