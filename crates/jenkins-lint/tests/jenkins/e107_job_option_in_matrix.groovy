pipeline {
    agent none
    stages {
        stage('Matrix') {
            matrix {
                axes {
                    axis {
                        name 'OS'
                        values 'linux', 'windows'
                    }
                }
                options {
                    quietPeriod(5)
                }
                stages {
                    stage('Build') {
                        steps { echo "build on ${OS}" }
                    }
                }
            }
        }
    }
}
