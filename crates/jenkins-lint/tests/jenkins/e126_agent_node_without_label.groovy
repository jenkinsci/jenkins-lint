pipeline {
    agent {
        node {
            customWorkspace '/w'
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
