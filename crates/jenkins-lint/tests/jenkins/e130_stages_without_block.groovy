pipeline {
    agent any
    stages {
        stage('A') {
            stages 'x'
        }
    }
}
