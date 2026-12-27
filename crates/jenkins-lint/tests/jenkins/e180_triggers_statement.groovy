pipeline {
    agent any
    triggers {
        def x = 1
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
