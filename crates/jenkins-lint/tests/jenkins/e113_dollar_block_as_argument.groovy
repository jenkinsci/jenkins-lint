pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                git(url: 'https://example.org/r.git', branch: ${BRANCH})
            }
        }
    }
}
