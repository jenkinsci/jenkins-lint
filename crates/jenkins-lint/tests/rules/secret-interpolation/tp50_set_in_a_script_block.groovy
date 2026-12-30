// Without def, a variable belongs to the whole script: another stage and a method read it.
pipeline {
    agent any
    stages {
        stage('Prepare') {
            steps {
                withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
                    script {
                        AUTH = params.DRY_RUN ? '' : "--token ${TOKEN}"
                    }
                }
            }
        }
        stage('Deploy') {
            steps {
                sh "deploy ${AUTH}"
                script {
                    publish()
                }
            }
        }
    }
}

def publish() {
    sh "publish ${AUTH}"
}
