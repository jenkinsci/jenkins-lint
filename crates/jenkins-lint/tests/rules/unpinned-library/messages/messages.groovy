@Library(['shared@main', 'utils']) _

library 'tools@develop'
library "deploy@${params.VERSION}"

pipeline {
    agent any
    libraries {
        lib('release@feature/new')
    }
    stages {
        stage('Build') {
            steps {
                sh 'make'
            }
        }
    }
}
