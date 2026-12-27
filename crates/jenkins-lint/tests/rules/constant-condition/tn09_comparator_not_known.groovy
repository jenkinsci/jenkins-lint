pipeline {
    agent any
    stages {
        stage('Deploy') {
            when {
                branch pattern: 'release|main', comparator: params.COMPARATOR
            }
            steps {
                sh 'make deploy'
            }
        }
    }
}
