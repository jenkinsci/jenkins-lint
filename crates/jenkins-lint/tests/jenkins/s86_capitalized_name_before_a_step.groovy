pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    QQ script {
                        echo 'a'
                    }
                }
            }
        }
    }
}
