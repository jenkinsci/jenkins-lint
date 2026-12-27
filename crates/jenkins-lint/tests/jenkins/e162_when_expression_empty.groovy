pipeline {
    agent any
    stages {
        stage('A') {
            when {
                expression {
                }
            }
            steps {
                echo 'a'
            }
        }
    }
}
