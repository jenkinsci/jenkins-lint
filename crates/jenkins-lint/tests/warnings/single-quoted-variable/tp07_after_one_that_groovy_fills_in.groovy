pipeline {
    agent any
    parameters {
        string(name: 'VERSION', defaultValue: '1.0')
    }
    stages {
        stage('Deploy') {
            steps {
                sh "echo '$VERSION' '\$VERSION'"
                sh """
                    echo '${VERSION}'
                    ./deploy.sh '\${VERSION}'
                """
            }
        }
    }
}
