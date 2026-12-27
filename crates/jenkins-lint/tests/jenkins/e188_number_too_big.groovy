pipeline {
    agent any
    stages {
        stage('A') {
            steps {
                sleep 9223372036854775808
            }
        }
    }
}
