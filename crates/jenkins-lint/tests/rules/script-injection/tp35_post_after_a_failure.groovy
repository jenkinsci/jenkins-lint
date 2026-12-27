def title = 'none'
pipeline {
    agent any
    stages {
        stage('Build') {
            steps {
                script {
                    if (env.STOP) {
                        title = env.CHANGE_TITLE
                        error 'stop'
                    }
                    title = 'done'
                }
            }
        }
    }
    post {
        failure {
            sh "echo ${title}"
        }
    }
}
