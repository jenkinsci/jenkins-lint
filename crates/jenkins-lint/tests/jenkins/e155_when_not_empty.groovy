pipeline {
    agent any
    stages {
        stage('A') {
            when {
                not {
                }
            }
            steps {
                echo 'a'
            }
        }
    }
}
