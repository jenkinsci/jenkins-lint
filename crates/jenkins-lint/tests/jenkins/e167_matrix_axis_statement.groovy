pipeline {
    agent any
    stages {
        stage('A') {
            matrix {
                axes {
                    axis {
                        name 'A'
                        values 'a'
                        def x = 1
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
