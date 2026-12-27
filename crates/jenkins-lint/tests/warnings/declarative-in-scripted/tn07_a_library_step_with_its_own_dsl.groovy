myPipeline {
    agent { label 'linux' }
    stages {
        stage('a') {
            steps { echo 'a' }
        }
    }
    post {
        always { echo 'x' }
    }
}
