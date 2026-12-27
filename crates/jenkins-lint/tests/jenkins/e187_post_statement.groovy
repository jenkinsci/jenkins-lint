pipeline {
    agent any
    post {
        def x = 1
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
