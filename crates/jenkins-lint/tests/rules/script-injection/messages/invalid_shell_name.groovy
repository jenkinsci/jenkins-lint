pipeline {
    agent any
    parameters {
        string(name: 'File-Name', defaultValue: 'a')
    }
    stages {
        stage('Build') {
            steps {
                sh "terraform apply -var name=${params.'File-Name'}"
            }
        }
    }
}
