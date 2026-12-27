pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    if (isUnix()) sh 'make'; else bat 'make'
                    def run = { x -> if (x) return else echo 'none' }
                    run(null)
                    powershell "docker rm -f app-${env.BUILD_NUMBER} 2>\$null"
                }
            }
        }
    }
}
