pipeline {
    agent any
    stages {
        stage('A') {
            matrix {
                axes {
                    axis {
                        values 'a'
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
