pipeline {
    agent any
    stages {
        stage('A') {
            when {
                beforeAgent true
            }
            steps {
                echo 'a'
            }
        }
    }
}
