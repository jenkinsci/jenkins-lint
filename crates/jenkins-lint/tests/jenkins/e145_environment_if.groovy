pipeline {
    agent any
    environment {
        if (x) {
            FOO = 'a'
        }
        BAR = 'b'
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
