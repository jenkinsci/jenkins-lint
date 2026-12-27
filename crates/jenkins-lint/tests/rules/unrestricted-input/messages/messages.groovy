pipeline {
    agent none
    stages {
        stage('Deploy') {
            input {
                message 'Deploy?'
            }
            steps {
                input 'Really?'
            }
        }
    }
}
