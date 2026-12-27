pipeline {
    agent {
        ecs {
            inheritFrom 'build'
        }
    }
    stages {
        stage('Build') {
            agent { dokcer { image 'maven' } }
            steps { sh 'make' }
        }
    }
}
