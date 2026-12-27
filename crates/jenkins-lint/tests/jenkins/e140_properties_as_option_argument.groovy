pipeline {
    agent any
    options {
        buildDiscarder(properties([]))
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
