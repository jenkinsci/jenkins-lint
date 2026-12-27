pipeline {
    agent any
    stages {
        stage('A') {
            when {
                changeRequest target: 'main', comparator: 'GLOB'
            }
            steps {
                echo 'a'
            }
        }
    }
}
