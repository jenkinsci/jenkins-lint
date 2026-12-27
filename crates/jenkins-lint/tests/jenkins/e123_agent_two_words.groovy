pipeline {
    agent any, none

    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
