pipeline {
    agent none
    stages {
        stage('Build') {
            agent { label 'linux' }
            steps { sh 'make' }
        }
        stage('Test') {
            agent { kubernetes { yaml 'spec: {}' } }
            steps { sh 'make test' }
        }
    }
}
