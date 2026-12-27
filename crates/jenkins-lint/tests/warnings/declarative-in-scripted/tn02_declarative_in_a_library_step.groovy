def call() {
    pipeline {
        agent any
        environment { A = '1' }
        stages {
            stage('a') {
                steps { echo 'a' }
            }
        }
    }
}
