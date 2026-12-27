pipeline {
    agent any
    options {
        timeout(time: config.get('timeout'), unit: 'MINUTES')
    }
    stages {
        stage('S') {
            steps {
                echo 'hi'
            }
        }
    }
}
