pipeline {
    agent { lable 'linux' }
    stages {
        stage('Build') {
            agent { lebel 'linux' }
            steps { echo 'build' }
        }
        stage('Test') {
            agent { labels 'linux' }
            steps { echo 'test' }
        }
        stage('Package') {
            agent { dckerfile { filename 'Dockerfile' } }
            steps { echo 'package' }
        }
    }
}
