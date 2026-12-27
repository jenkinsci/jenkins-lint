node('built-in') {
    sh 'make'
}
node('linux || master') {
    sh 'make'
}
pipeline {
    agent { label 'built-in' }
    stages {
        stage('Build') {
            agent { label 'docker || master' }
            steps {
                sh 'make'
            }
        }
    }
}
