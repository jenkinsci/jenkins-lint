pipeline {
    agent any
    options {
        buildDiscarder(logRotator(numToKeepStr: '10'))
        skipStagesAfterUnstable()
    }
    stages {
        stage('Build') {
            options {
                buildDiscarder(logRotator(numToKeepStr: '1'))
                timeout(time: 5, unit: 'MINUTES')
            }
            steps { echo 'build' }
        }
        stage('Test') {
            options {
                skipStagesAfterUnstable()
                disableConcurrentBuilds()
            }
            steps { echo 'test' }
        }
    }
}
