pipeline {
    agent any
    stages {
        stage('A') {
            when {
                branch patern: 'a'
            }
            steps {
                echo 'a'
            }
        }
    }
}
