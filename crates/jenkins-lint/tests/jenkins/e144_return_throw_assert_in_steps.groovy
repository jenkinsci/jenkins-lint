pipeline {
    agent any
    stages {
        stage('A') {
            steps {
                return
                throw new Exception('x')
                assert x
            }
        }
    }
}
