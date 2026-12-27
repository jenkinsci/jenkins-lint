pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    def string name = 'app'
                    echo name
                }
            }
        }
    }
}
