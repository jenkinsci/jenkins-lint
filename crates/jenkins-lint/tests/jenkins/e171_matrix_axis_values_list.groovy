pipeline {
    agent any
    stages {
        stage('A') {
            matrix {
                axes {
                    axis {
                        name 'A'
                        values(['a', 'b'])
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
