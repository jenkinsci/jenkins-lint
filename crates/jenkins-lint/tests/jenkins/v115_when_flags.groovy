pipeline {
    agent any
    stages {
        stage('A') {
            when {
                beforeAgent false
                beforeInput true
                beforeOptions true
                branch 'a'
            }
            steps {
                echo 'a'
            }
        }
    }
}
