pipeline {
    agent any
    stages {
        stage('A') {
            steps {
                script {
                    echo 'a'
                    @NonCPS
                }
            }
        }
    }
}
