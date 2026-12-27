pipeline {
    agent none
    stages {
        stage('Build') {
            agent {
                dockerfile {
                    label 'master'
                }
            }
            steps {
                sh 'make'
            }
        }
        stage('Test') {
            matrix {
                agent { label 'built-in' }
                axes {
                    axis {
                        name 'OS'
                        values 'linux', 'windows'
                    }
                }
                stages {
                    stage('Unit') {
                        steps {
                            sh 'make test'
                        }
                    }
                }
            }
        }
    }
}
