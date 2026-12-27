pipeline {
    agent any
    stages {
        stage('A') {
            steps {
                parallel(
                    a: { echo 'a' },
                    failFast: 'yes'
                )
            }
        }
    }
}
