pipeline {
    agent {
        docker { image 'maven' }
    }
    stages {
        stage('Build') {
            steps {
                script {
                    docker.image('registry.example.com:5000/tools/node:latest').inside {
                        sh 'make'
                    }
                    docker.image('localhost:5000/tools:1.4').pull()
                }
            }
        }
    }
}
