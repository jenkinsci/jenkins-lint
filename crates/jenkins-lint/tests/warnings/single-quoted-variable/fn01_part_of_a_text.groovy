pipeline {
    agent any
    parameters {
        string(name: 'VERSION', defaultValue: '1.0')
    }
    stages {
        stage('Deploy') {
            steps {
                sh '''
                    echo 'Deploying $VERSION'
                    curl --data 'version=$VERSION' https://example.com
                '''
            }
        }
    }
}
