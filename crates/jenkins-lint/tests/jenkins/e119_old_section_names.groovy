pipeline {
    agent any
    properties {
        buildDiscarder(logRotator(numToKeepStr: '5'))
    }
    jobProperties {
        buildDiscarder(logRotator(numToKeepStr: '5'))
    }
    notifications {
        always {
            echo 'n'
        }
    }
    postBuild {
        always {
            echo 'p'
        }
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
