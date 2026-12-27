pipeline {
    agent any
    options {
        [a: 1]
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
