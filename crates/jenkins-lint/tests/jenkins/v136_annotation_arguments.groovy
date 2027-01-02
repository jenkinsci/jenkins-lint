@Library(
    value = 'shared@main',
    changelog = false
) _

@SuppressWarnings(['unused', 'unchecked'])
def name() {
    return 'x'
}

@SuppressWarnings('un' + 'used')
def other() {
    return 'y'
}

pipeline {
    agent any
    stages {
        stage('Build') {
            steps {
                echo 'x'
            }
        }
    }
}
