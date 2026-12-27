pipeline {
    agent {
        label 'a'
        docker 'b'
    }

    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
