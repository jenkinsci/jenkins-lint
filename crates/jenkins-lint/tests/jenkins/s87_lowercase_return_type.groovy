private string app() {
    return 'app'
}

pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    echo app()
                }
            }
        }
    }
}
