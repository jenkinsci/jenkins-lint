pipeline {
    agent any
    options {
        timeout(time: stage('x'), unit: 'HOURS')
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
