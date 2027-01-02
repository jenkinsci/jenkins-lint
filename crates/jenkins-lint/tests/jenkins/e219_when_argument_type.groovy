pipeline {
    agent any
    stages {
        stage('A') {
            when {
                tag pattern: 'v*', comparator: 1
            }
            steps {
                echo 'a'
            }
        }
    }
}
