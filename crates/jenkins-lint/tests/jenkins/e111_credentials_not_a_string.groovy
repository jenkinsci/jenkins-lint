pipeline {
    agent any
    environment {
        TOKEN = credentials(ID)
    }
    stages {
        stage('S') {
            steps {
                echo 'hi'
            }
        }
    }
}
