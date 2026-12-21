pipeline {
    agent any
    stages {
        stage('Release') {
            when { expression { env.BRANCH_NAME == 'origin/main' } }
            steps { sh './release.sh' }
        }
        stage('Docs') {
            steps {
                script {
                    if (BRANCH_NAME == 'refs/heads/main') {
                        sh './docs.sh'
                    }
                }
            }
        }
    }
}
