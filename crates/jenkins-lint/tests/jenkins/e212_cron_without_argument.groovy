pipeline {
    agent any
    triggers {
        cron()
    }
    stages {
        stage('S') {
            steps { echo 'x' }
        }
    }
}
