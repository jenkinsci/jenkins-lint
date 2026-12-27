def first(BufferedReader in) {
    in.readLine()
}

pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                echo 'x'
            }
        }
    }
}
