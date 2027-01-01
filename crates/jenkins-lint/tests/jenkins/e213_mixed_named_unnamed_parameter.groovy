pipeline {
    agent any
    parameters {
        choice(name: 'S', choices ['a', 'b'])
    }
    stages {
        stage('S') {
            steps { echo 'x' }
        }
    }
}
