pipeline {
    agent any
    environment 'x'
    tools 'x'
    options 'x'
    post 'x'
    triggers 'x'
    parameters 'x'
    libraries 'x'
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
