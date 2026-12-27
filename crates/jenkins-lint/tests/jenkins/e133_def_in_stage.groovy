pipeline {
    agent any
    stages {
        stage('A') {
            def x = 1
            steps {
                echo 'a'
            }
        }
    }
}
