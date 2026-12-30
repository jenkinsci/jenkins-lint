pipeline {
    agent any
    parameters {
        string(name: 'VERSION', defaultValue: '1.0')
    }
    stages {
        stage('Deploy') {
            steps {
                sh "./deploy.sh --version '${params.VERSION}'"
                sh "curl --data 'version=${params.VERSION}' https://example.com"
                script {
                    def branch = env.CHANGE_BRANCH
                    sh "git checkout '${branch}'"
                }
                // An inner shell reads what is in single quotes.
                sh "bash -c './deploy.sh ${params.VERSION}'"
                sh "./deploy.sh --version \"${params.VERSION}\""
            }
        }
    }
}
