pipeline {
    agent any
    stages {
        stage('A') {
            when {
                branch pattern: 'release-\\d+', comparator: 'REGEXP'
                buildingTag()
                changeRequest target: 'main', author: "${env.OWNER}", comparator: 'GLOB'
                changelog '.*\\[deploy\\].*'
                changeset pattern: '**/*.js', caseSensitive: true
                environment name: 'DEPLOY_TO', value: 'production', ignoreCase: true
                equals expected: 2, actual: currentBuild.number
                isRestartedRun()
                tag pattern: 'v*', comparator: 'GLOB'
                triggeredBy cause: 'UserIdCause', detail: 'admin'
                branch env.MAIN
                tag null
                expression { -> }
            }
            steps {
                echo 'a'
            }
        }
    }
}
