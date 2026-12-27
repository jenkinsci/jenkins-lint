pipeline {
    agent any
    libraries {
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
