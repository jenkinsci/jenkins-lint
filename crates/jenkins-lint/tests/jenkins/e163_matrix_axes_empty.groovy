pipeline {
    agent any
    stages {
        stage('A') {
            matrix {
                axes {
                }
                stages {
                    stage('B') {
                        steps {
                            echo 'b'
                        }
                    }
                }
            }
        }
    }
}
