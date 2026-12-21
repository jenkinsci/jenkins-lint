// origin/main next to main in the same anyOf is a harmless fallback.
pipeline {
    agent any
    stages {
        stage('Release') {
            when {
                anyOf {
                    branch 'main'
                    branch 'origin/main'
                    branch '*/main'
                }
            }
            steps { sh './release.sh' }
        }
        stage('Tag') {
            when {
                anyOf {
                    tag 'v*'
                    tag 'refs/tags/v*'
                }
            }
            steps { sh './publish.sh' }
        }
        stage('Regex') {
            when { branch pattern: 'origin/.*|main', comparator: 'regexp' }
            steps { sh './stage.sh' }
        }
    }
}
