pipeline {
    agent {
    }

    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
