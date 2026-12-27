pipeline {
    agent any
    stages {
        stage('A') {
            steps {
                parallel(
                    a: { echo 'a' },
                    b: { echo 'b' }
                )
            }
        }
    }
}
