pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    def name = ''
                    params.NAME || name = 'app'
                }
            }
        }
    }
}
