pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    Notify default: 'x', channel: 'ops'
                    Notify class: 'x'
                }
            }
        }
    }
}
