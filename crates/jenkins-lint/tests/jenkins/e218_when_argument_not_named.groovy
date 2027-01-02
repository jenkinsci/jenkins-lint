pipeline {
    agent any
    stages {
        stage('A') {
            when {
                changeRequest 'main'
            }
            steps {
                echo 'a'
            }
        }
    }
}
