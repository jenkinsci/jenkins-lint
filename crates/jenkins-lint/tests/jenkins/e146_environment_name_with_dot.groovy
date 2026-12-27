pipeline {
    agent any
    environment {
        env.FOO = 'c'
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
