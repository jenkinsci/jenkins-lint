pipeline {
    agent any
    stages {
        stage('A') {
            when {
                not 'a'
            }
            steps {
                echo 'a'
            }
        }
    }
}
