pipeline {
    agent any
    stages {
        stage('A') {
            when {
                changeRequest event: 'opened'
            }
            steps {
                echo 'a'
            }
        }
    }
}
