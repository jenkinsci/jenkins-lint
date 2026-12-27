pipeline {
    agent any
    stages {
        stage('A') {
            matrix {
                axes {
                    axis {
                        name 'A'
                        values 'a'
                        values 'b'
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
