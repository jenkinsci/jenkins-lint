pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    def kind = 'a'
                    if (kind = 'b') {
                        echo 'b'
                    }
                }
            }
        }
    }
}
