pipeline {
    agent any
    options {
        timestamps {
            echo 'x'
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
