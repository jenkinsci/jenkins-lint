pipeline {
    agent any
    stages {
        stage('S') {
            when {
                beforeAgent 'true'
                branch 'main'
            }
            steps {
                echo 'hi'
            }
        }
    }
}
