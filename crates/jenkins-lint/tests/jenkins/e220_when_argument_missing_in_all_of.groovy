pipeline {
    agent any
    stages {
        stage('A') {
            when {
                allOf {
                    branch()
                    tag 'v*'
                }
            }
            steps {
                echo 'a'
            }
        }
    }
}
