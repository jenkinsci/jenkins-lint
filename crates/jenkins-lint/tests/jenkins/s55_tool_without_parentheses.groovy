pipeline {
    agent any
    tools {
        Maven 'M3'
    }
    stages {
        stage('S') {
            steps {
                echo 'hi'
            }
        }
    }
}
