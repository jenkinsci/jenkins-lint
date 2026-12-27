pipeline {
    agent any
    stages {
        stage('A') {
            steps {
                echo 'x'
                parallel(
                    a: { echo 'a' },
                    b: { echo 'b' }
                )
            }
        }
    }
}
