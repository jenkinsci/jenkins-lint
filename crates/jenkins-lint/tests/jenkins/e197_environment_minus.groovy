pipeline {
    agent any
    environment {
        FOO = 'a' - 'b'
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
