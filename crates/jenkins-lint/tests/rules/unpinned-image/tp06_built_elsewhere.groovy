pipeline {
    agent { docker { image 'maven' } }
    stages {
        stage('Build') {
            agent { label 'builder' }
            steps {
                sh 'docker build -t maven .'
                sh 'docker build -t app . && docker run -t node npm test'
                script {
                    docker.image('node').inside { sh 'npm test' }
                    docker.build('python:ci')
                    docker.image('python').inside { sh 'pytest' }
                    docker.build('golang')
                    docker.image('golang').pull()
                }
            }
        }
        stage('Test') {
            agent { label 'other' }
            steps {
                script {
                    docker.image('golang').inside { sh 'go test' }
                }
            }
        }
    }
}
