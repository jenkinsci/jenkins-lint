pipeline {
    agent any
    options {
        skipDefaultCheckout(false)
    }
    stages {
        stage('Build') {
            steps {
                script {
                    def version = readFile('VERSION')
                    sh "make VERSION=${version}"
                }
            }
        }
    }
}
