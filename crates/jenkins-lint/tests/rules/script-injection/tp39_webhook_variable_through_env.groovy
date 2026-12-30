// env.pr_title is still the webhook's value after Groovy's pr_title is set.
pipeline {
    agent any
    triggers {
        GenericTrigger(genericVariables: [[key: 'pr', value: '$.pull_request']], token: 'my-project')
    }
    stages {
        stage('Prepare') {
            steps {
                script {
                    pr_title = shorten(pr_title)
                }
            }
        }
        stage('Build') {
            steps {
                sh "echo ${env.pr_title}"
            }
        }
    }
}
