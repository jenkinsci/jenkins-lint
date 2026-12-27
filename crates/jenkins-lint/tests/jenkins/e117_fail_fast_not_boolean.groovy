pipeline {
    agent any
    stages {
        stage('S') {
            failFast 'yes'
            parallel {
                stage('A') {
                    steps {
                        echo 'hi'
                    }
                }
            }
        }
    }
}
