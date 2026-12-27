def (a, 1) = [1, 2]
pipeline {
    agent any
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
