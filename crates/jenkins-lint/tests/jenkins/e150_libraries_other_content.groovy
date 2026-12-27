pipeline {
    agent any
    libraries {
        lib('a@1')
        library 'b'
        lib
        def x = 1
    }
    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
