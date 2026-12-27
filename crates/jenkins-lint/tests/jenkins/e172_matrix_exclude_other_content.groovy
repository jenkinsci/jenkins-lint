pipeline {
    agent any
    stages {
        stage('A') {
            matrix {
                axes {
                    axis {
                        name 'OS'
                        values 'linux', 'windows'
                    }
                }
                excludes {
                    axis {
                        name 'OS'
                        values 'linux'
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
