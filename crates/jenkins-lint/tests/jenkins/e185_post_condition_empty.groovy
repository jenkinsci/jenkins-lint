pipeline {
    agent any
    post {
        always {
        }
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
