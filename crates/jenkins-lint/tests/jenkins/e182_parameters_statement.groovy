pipeline {
    agent any
    parameters {
        def x = 1
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
