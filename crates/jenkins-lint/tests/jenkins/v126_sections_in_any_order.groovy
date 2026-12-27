pipeline {
    post {
        always {
            echo 'p'
        }
    }
    stages {
        stage('A') {
            post {
                always {
                    echo 'p'
                }
            }
            steps {
                echo 'a'
            }
        }
    }
    agent any
}
