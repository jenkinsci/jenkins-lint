pipeline {
    agent any
    stages {
        stage('Build') {
            when {
                anyOf {
                    branch pattern: 'origin/main', comparator: 'GLOB'
                    branch comparator: 'GLOB', pattern: 'main'
                    branch comparator: 'REGEXP', pattern: '^release/.*$'
                }
            }
            steps {
                sh 'make'
            }
        }
    }
}
