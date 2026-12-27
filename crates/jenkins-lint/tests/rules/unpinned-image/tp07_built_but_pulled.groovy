pipeline {
    agent { label 'builder' }
    stages {
        stage('Build') {
            steps {
                sh 'docker build -t maven .'
                sh 'docker build -t golang .'
                sh "docker build -t node:${env.BUILD_ID} ."
                script {
                    docker.image('node').inside { sh 'npm test' }
                }
            }
        }
        stage('Always pull') {
            agent {
                docker {
                    image 'maven'
                    alwaysPull true
                }
            }
            steps { sh 'mvn verify' }
        }
        stage('Other node') {
            agent {
                docker {
                    image 'golang'
                    label 'other'
                }
            }
            steps { sh 'go test' }
        }
    }
}
