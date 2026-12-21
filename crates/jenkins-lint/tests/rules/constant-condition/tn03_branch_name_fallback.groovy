// origin/main is a harmless fallback when the file also checks main.
pipeline {
    agent any
    stages {
        stage('Release') {
            when { expression { env.BRANCH_NAME == 'main' || env.BRANCH_NAME == 'origin/main' } }
            steps { sh './release.sh' }
        }
    }
}
