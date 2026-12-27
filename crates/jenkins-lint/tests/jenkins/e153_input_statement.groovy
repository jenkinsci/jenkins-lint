pipeline {
    agent any
    stages {
        stage('A') {
            input {
                message 'a'
                def x = 1
            }
            steps {
                echo 'a'
            }
        }
    }
}
