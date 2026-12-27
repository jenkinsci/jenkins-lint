pipeline {
    agent any
    stages {
        stage('A') {
            steps {
                echo utils.stage('x')
                echo utils.node('x')
                echo utils.properties()
                echo utils.parallel()
            }
        }
    }
}
