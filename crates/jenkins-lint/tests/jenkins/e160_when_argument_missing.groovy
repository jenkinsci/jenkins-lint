pipeline {
    agent any
    stages {
        stage('A') {
            when {
                environment name: 'A'
            }
            steps {
                echo 'a'
            }
        }
    }
}
