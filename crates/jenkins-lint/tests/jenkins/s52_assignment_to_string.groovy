pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    def config = ['name' = 'app']
                    echo config.name
                }
            }
        }
    }
}
