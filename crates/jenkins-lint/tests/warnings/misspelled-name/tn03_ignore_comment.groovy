pipeline {
    agent any
    options {
        // jenkins-lint: ignore[misspelled-name] our own plugin has it
        timeouts(time: 1)
    }
    stages {
        stage('Build') {
            steps {
                echo 'x'
            }
        }
    }
}
