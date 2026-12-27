pipeline {
    agent any
    stages {
        stage('A') {
            when {
                def x = 1
                branch 'a'
            }
            steps {
                echo 'a'
            }
        }
    }
}
