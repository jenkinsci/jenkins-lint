pipeline {
    agent any
    stages {
        stage('Load test') {
            steps {
                sh 'mvn gatling:test'
                gatlingArchive()
            }
        }
    }
}
