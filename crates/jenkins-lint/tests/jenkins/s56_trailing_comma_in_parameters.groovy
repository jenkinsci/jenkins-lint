def tag(name, ) {
    echo name
}

pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    tag('v1')
                }
            }
        }
    }
}
