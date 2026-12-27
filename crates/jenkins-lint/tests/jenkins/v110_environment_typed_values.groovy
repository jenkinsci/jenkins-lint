pipeline {
    agent any
    environment {
        String FOO = 'a'
        def BAR = 'b'
        BAZ = 'c'
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
