pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    def tag(name) {
                        sh "git tag ${name}"
                    }
                    tag('v1')
                }
            }
        }
    }
}
