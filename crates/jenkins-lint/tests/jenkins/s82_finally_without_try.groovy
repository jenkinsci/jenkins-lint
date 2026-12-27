pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    finally {
                        echo 'done'
                    }
                }
            }
        }
    }
}
