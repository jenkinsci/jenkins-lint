pipeline {
    agent any
    parameters {
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
