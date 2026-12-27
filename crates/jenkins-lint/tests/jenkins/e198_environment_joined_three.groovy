pipeline {
    agent any
    environment {
        FOO = 'a' + 'b' + 'c'
        BAR = 'a' + b + 'c'
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
