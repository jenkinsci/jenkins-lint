pipeline {
    agent any
    stages {
        stage('A') {
            when 'x'
            steps {
                echo 'a'
            }
        }
    }
}
