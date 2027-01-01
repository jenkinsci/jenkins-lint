pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    sh(script: 'ls',
                        returnStdout: true)
                }
                sh script:
                    'ls',
                    returnStdout: true
                sh script /* a comment
                    on two lines */ : 'ls', returnStdout: true
                sh(script
                    : 'ls'
                    , returnStdout: true)
            }
        }
    }
}
