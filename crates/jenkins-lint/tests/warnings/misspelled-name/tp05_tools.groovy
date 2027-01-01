pipeline {
    agent any
    tools {
        mavn 'm3'
        nodeJS 'n20'
    }
    stages {
        stage('Build') {
            tools {
                gradel 'g8'
            }
            steps {
                echo 'x'
            }
        }
    }
}
