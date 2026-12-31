pipeline {
    agent any
    stages {
        stage(Docker Push) {
            steps { echo 'x' }
        }
    }
}
