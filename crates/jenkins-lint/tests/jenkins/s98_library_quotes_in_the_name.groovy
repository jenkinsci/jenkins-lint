@Library('lib@v1.'0'.8') _

pipeline {
    agent any
    stages {
        stage('Build') {
            steps {
                echo 'x'
            }
        }
    }
}
