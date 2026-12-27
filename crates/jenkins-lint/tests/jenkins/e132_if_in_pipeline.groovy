pipeline {
    agent any
    if (x) {
        echo 'x'
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
