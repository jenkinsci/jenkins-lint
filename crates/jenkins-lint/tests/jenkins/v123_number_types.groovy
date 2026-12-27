pipeline {
    agent any
    stages {
        stage('A') {
            steps {
                sleep 1.5
                sleep 0x10
                sleep 10L
                sleep(-5)
                sleep 9223372036854775807
            }
        }
    }
}
