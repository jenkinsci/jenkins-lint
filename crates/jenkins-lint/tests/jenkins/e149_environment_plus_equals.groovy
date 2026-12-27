pipeline {
    agent any
    environment {
        FOO += 'a'
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
