pipeline {
    agent {
        docker()
    }

    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
