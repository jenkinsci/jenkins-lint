pipeline {
    agent any
    stages {
        stage('A') {
            when {
                triggeredBy 'UserIdCause', 'admin'
            }
            steps {
                echo 'a'
            }
        }
    }
}
