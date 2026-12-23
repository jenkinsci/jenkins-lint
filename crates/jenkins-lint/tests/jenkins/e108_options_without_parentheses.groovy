pipeline {
    agent any
    options {
        skipDefaultCheckout()
        disableConcurrentBuilds
    }
    stages {
        stage('Build') {
            options {
                timestamps
            }
            steps { echo 'build' }
        }
    }
}
