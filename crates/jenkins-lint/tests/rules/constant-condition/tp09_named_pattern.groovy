pipeline {
    agent any
    stages {
        stage('Build') {
            when {
                anyOf {
                    branch pattern: 'origin/main', comparator: 'GLOB'
                    branch comparator: 'equals', pattern: 'refs/heads/release'
                    tag comparator: 'GLOB', pattern: 'refs/tags/v1'
                    tag pattern: '^v1$', comparator: 'other'
                }
            }
            steps {
                sh 'make'
            }
        }
    }
}
