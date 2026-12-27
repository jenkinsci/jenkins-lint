pipeline {
    agent any
    stages {
        stage('A') {
            when {
                branch {
                    tag 'a'
                }
            }
            steps {
                echo 'a'
            }
        }
    }
}
