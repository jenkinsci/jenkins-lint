pipeline {
    agent somewhere

    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
