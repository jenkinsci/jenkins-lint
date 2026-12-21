// BRANCH_NAME comes from GIT_BRANCH here, so it has the remote.
pipeline {
    agent any
    environment {
        BRANCH_NAME = "${env.GIT_BRANCH}"
        TAG_NAME = "${env.GIT_TAG}"
    }
    stages {
        stage('Release') {
            when { branch 'origin/main' }
            steps { sh './release.sh' }
        }
        stage('Tag') {
            when { tag 'refs/tags/v*' }
            steps { sh './publish.sh' }
        }
    }
}
