pipeline {
    agent any
    environment {
        foo$bar = 'c'
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
