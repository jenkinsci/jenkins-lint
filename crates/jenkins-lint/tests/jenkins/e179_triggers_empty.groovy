pipeline {
    agent any
    triggers {
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
