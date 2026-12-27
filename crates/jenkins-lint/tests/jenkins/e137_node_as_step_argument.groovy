pipeline {
    agent any
    stages {
        stage('A') {
            steps {
                echo(node('x') {
                    pwd()
                })
            }
        }
    }
}
