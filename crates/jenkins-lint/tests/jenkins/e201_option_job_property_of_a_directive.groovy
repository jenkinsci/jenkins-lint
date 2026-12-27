pipeline {
    agent any
    options {
        parameters([])
        pipelineTriggers([])
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
