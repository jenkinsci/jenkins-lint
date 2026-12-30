pipeline {
    agent any
    parameters {
        string(name: 'VERSION', defaultValue: '1.0')
    }
    stages {
        stage('Deploy') {
            steps {
                sh "./deploy.sh --version '\$VERSION'"
                sh './deploy.sh --version \'$VERSION\''
                sh(script: "./deploy.sh --version='\${VERSION}'", returnStatus: true)
            }
        }
    }
}
