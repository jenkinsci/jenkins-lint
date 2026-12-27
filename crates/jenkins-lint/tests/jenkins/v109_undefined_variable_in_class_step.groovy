pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    step([$class: 'ArtifactArchiver', artifacts: ${FILES}])
                }
            }
        }
    }
}
