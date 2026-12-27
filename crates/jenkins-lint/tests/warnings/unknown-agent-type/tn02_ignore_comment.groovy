pipeline {
    agent {
        ecs { // jenkins-lint: ignore[unknown-agent-type] from the amazon-ecs plugin
            inheritFrom 'build'
        }
    }
    stages {
        stage('Build') {
            steps { sh 'make' }
        }
    }
}
