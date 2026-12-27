pipeline {
    agent {
        node {
            label 'a'
            def x = 1
        }
    }

    stages {
        stage('A') {
            steps {
                echo 'a'
            }
        }
    }
}
