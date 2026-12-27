pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    print('a' + 'b': 1)
                }
            }
        }
    }
}
