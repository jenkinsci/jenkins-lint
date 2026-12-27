pipeline {
    agent any
    environment {
        FOO = foo.bar('a')
        BAR = "${foo.bar('a')}"
        BAZ = foo.bar
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
