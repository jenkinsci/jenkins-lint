pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                echo(message: 'a', message: 'b')
            }
        }
    }
}
