pipeline {
    agent any
    stages {
        stage('A') {
            if (x) {
                echo 'x'
            }
            steps {
                echo 'a'
            }
        }
    }
}
