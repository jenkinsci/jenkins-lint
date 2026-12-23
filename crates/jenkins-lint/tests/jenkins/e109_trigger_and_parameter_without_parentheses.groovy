pipeline {
    agent any
    triggers {
        pollSCM
    }
    parameters {
        string
    }
    stages {
        stage('Build') {
            steps { echo 'build' }
        }
    }
}
