pipeline {
    agent any
    stages {
        stage('A') {
            input {
                message 'a'
                message 'b'
                timeout 5
            }
            steps {
                echo 'a'
            }
        }
    }
}
