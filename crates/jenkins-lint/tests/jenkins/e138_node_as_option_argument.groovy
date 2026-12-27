pipeline {
    agent any
    options {
        buildDiscarder(logRotator(numToKeepStr: node('x')))
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
