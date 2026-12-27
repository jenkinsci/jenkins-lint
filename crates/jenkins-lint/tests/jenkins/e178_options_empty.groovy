pipeline {
    agent any
    options {
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
