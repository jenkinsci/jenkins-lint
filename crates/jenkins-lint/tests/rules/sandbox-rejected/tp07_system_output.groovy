pipeline {
    agent any
    stages {
        stage('Build') {
            steps {
                script {
                    System.out.println('building')
                    java.lang.System.err.println('warning')
                }
                echo "${System.err.println('x')}"
            }
        }
    }
}
