pipeline {
    agent any
    environment {
        FOO = ${BAR}
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
