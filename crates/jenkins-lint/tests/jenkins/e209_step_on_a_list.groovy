pipeline {
    agent any
    stages {
        stage('A') {
            steps {
                ['a'].each { echo it }
                (1 + 2)
                1
            }
        }
    }
}
