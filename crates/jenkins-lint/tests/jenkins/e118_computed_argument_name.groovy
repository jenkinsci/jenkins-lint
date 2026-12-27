pipeline {
    agent any
    options {
        timeout(time: 1, (params.UNIT): 'HOURS')
    }
    stages {
        stage('S') {
            steps {
                echo((params.NAME): 'x')
            }
        }
    }
}
