pipeline {
    agent { aws 'linux' }
    stages {
        stage('Build') {
            agent { pod 'linux' }
            steps { echo 'build' }
        }
        stage('Test') {
            agent { nod 'linux' }
            steps { echo 'test' }
        }
    }
}
