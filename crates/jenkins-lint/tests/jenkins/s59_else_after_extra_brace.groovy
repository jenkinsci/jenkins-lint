pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    if (isUnix()) {
                        sh 'make'
                        }
                    }
                    else {
                        bat 'make'
                    }
                }
            }
        }
    }
}
