pipeline {
    agent any
    stages {
        stage('A') {
            when {
                anyOf {
                }
            }
            steps {
                echo 'a'
            }
        }
    }
}
