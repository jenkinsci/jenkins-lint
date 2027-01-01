pipeline {
    agent any
    options {
        timout(time: 1, unit: 'HOURS')
        buildDiscader(logRotator(numToKeepStr: '5'))
        skipDefaultCheckot()
        timestamp()
        ansicolour('xterm')
    }
    stages {
        stage('Build') {
            options {
                retyr(3)
            }
            steps {
                echo 'x'
            }
        }
    }
}
