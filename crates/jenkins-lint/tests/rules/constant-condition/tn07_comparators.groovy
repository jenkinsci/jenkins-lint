pipeline {
    agent any
    stages {
        stage('Exact') {
            when { branch pattern: '*/main', comparator: 'EQUALS' }
            steps { sh './release.sh' }
        }
        stage('Computed') {
            when { branch pattern: 'origin/main', comparator: params.COMPARATOR }
            steps { sh './release.sh' }
        }
        stage('Any tag') {
            when { tag '*.*' }
            steps { sh './publish.sh' }
        }
    }
}
