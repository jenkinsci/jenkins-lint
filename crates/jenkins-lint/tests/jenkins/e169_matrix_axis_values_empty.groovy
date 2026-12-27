pipeline {
    agent any
    stages {
        stage('A') {
            matrix {
                axes {
                    axis {
                        name 'A'
                        values()
                    }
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
