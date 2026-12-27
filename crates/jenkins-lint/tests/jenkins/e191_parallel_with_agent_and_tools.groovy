pipeline {
    agent any
    stages {
        stage('A') {
            agent any
            tools {
                maven env.M
            }
            parallel {
                stage('B') {
                    steps {
                        echo 'b'
                    }
                }
            }
        }
    }
}
