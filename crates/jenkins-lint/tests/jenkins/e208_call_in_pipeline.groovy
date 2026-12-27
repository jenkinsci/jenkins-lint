pipeline {
    agent any
    ['a'].each { echo it }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
