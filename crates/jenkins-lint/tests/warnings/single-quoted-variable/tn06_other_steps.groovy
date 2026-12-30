pipeline {
    agent any
    parameters {
        string(name: 'VERSION', defaultValue: '1.0')
    }
    stages {
        stage('Deploy') {
            steps {
                echo 'Set \'$VERSION\' to deploy'
                bat 'deploy.cmd \'$VERSION\''
                powershell 'Write-Host \'$VERSION\''
            }
        }
    }
}
