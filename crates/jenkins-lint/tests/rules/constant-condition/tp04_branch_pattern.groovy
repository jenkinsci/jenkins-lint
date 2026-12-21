pipeline {
    agent any
    stages {
        stage('Release') {
            when { branch 'origin/main' }
            steps { sh './release.sh' }
        }
        stage('Staging') {
            when {
                anyOf {
                    branch '*/staging'
                    branch pattern: 'release/.*'
                    allOf {
                        not { branch 'main' }
                        branch pattern: '^hotfix-\\d+$', comparator: 'GLOB'
                    }
                }
            }
            steps { sh './stage.sh' }
        }
        stage('Tag') {
            when { tag 'refs/tags/v*' }
            steps { sh './publish.sh' }
        }
    }
}
