pipeline {
    agent any
    libraries {
        lib('a@1')
        lib('b@2')
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
