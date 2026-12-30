pipeline {
    agent any
    environment {
        REGISTRY = 'registry.example.com'
        MAIL = credentials('mail')
    }
    stages {
        stage('Push') {
            steps {
                sh '''
                    git config user.email '${MAIL}'
                    docker login '$REGISTRY'
                '''
                sh 'docker tag app \'$REGISTRY\'/app:\'$BUILD_NUMBER\''
            }
        }
    }
}
