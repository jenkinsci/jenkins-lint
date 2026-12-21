pipeline {
    agent any
    stages {
        stage('Build') {
            when { branch 'main' }
            steps { sh './build.sh' }
        }
        stage('Release') {
            when { branch 'origin/main' }
            steps { sh './release.sh' }
        }
        stage('Both') {
            when {
                allOf {
                    branch 'main'
                    branch 'origin/main'
                }
            }
            steps { sh './both.sh' }
        }
        stage('Glob') {
            when { branch pattern: 'release/.*', comparator: 'glob' }
            steps { sh './stage.sh' }
        }
    }
}
