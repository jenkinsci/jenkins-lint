pipeline {
    agent any
    options {
        timestamps()
        timestamps()
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
