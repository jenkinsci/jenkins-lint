pipeline {
    agent any
    triggers {
        pollSCM('H * * * *', 'H * * * *')
    }
    stages {
        stage('S') {
            steps { echo 'x' }
        }
    }
}
