pipeline {
    agent any
    stages {
        stage('A') {
            steps {
                script('x') {
                    echo 'a'
                }
            }
        }
    }
}
