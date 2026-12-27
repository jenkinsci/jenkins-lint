pipeline {
    agent {
        none {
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
