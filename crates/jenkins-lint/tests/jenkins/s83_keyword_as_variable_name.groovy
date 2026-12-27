pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    const x = 1
                    echo "${x}"
                }
            }
        }
    }
}
