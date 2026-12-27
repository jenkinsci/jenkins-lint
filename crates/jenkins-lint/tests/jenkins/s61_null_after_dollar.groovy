pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    powershell "docker rm -f app-${env.BUILD_NUMBER} 2>$null"
                }
            }
        }
    }
}
