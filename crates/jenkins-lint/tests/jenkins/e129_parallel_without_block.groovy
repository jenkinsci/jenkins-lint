pipeline {
    agent any
    stages {
        stage('A') {
            parallel 'x'
        }
    }
}
