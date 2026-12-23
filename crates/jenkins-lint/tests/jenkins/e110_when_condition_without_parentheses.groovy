pipeline {
    agent any
    stages {
        stage('Tag') {
            when { buildingTag }
            steps { echo 'tag' }
        }
        stage('Not a change request') {
            when {
                not { changeRequest }
            }
            steps { echo 'branch' }
        }
    }
}
