pipeline {
    agent any
    stages {
        stage('Build') {
            when {
                anyOf {
                    branch '^main'
                    branch 'main$'
                    branch 'feature.+'
                    branch 'v\\d'
                    branch '(main|develop)'
                    branch 'release/.*'
                    branch 'feature.*'
                    branch '.*'
                }
            }
            steps {
                sh 'make'
            }
        }
    }
}
