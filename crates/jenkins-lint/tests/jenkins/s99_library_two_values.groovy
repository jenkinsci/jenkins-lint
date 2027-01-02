@Library('a@main', 'b@main') _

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
