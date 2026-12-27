pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    native def first
                    def java.util.Date second
                    string third = 1
                    echo "${first} ${second} ${third}"
                }
            }
        }
    }
}
