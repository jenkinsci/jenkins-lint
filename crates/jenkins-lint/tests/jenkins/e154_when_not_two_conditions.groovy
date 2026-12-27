pipeline {
    agent any
    stages {
        stage('A') {
            when {
                not {
                    branch 'a'
                    branch 'b'
                }
            }
            steps {
                echo 'a'
            }
        }
    }
}
