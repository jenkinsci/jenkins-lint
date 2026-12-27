pipeline {
    agent any
    stages {
        stage('A') {
            parallel {
                stage('B') {
                    matrix {
                        axes {
                            axis {
                                name 'OS'
                                values 'linux', 'windows'
                            }
                        }
                        stages {
                            stage('C') {
                                steps {
                                    echo 'c'
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
