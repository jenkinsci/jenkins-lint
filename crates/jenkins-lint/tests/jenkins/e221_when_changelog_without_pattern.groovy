pipeline {
    agent any
    stages {
        stage('A') {
            when {
                changelog()
            }
            steps {
                echo 'a'
            }
        }
    }
}
