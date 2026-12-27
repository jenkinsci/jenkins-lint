pipeline {
    agent('x') {
        label 'linux'
    }

    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
