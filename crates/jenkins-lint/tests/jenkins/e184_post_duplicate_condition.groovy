pipeline {
    agent any

    post {
        always {
            echo 'a'
        }
        always {
            echo 'b'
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
