pipeline {
    agent any
    environment {
        A = 1
        B = true
        C = null
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
