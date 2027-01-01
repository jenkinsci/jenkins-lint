pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    import groovy.json.JsonOutput
                    echo JsonOutput.toJson([a: 1])
                }
            }
        }
    }
}
