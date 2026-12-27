pipeline {
    agent any
    post {
        always 'x'
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
