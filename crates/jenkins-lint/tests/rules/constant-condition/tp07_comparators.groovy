pipeline {
    agent any
    stages {
        stage('Exact') {
            when { branch pattern: 'refs/heads/main', comparator: 'EQUALS' }
            steps { sh './release.sh' }
        }
        stage('Remote') {
            when { branch 'remotes/origin/main' }
            steps { sh './release.sh' }
        }
        stage('Alternatives') {
            when { branch '(main|develop)' }
            steps { sh './release.sh' }
        }
        stage('One or more') {
            when { tag 'v.+' }
            steps { sh './publish.sh' }
        }
    }
}
