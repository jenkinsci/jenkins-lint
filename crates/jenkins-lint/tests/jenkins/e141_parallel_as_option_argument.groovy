pipeline {
    agent any
    options {
        buildDiscarder(parallel(a: 1))
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
