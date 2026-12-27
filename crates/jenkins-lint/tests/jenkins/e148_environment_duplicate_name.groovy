pipeline {
    agent any
    environment {
        FOO = 'a'
        FOO = 'b'
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
