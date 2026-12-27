pipeline {
    agent {
        docker {
            image 'a'
            args '-v x:y'
            label 'l'
            reuseNode true
        }
    }

    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
