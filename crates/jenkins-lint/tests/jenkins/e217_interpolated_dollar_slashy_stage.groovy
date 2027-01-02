pipeline {
    agent any
    stages {
        stage($/Build ${env.BUILD_NUMBER}/$) {
            steps {
                echo 'ok'
            }
        }
    }
}
