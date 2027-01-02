@Library(shared-lib@main) _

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
