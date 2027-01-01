if (true) import groovy.json.JsonOutput

pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                echo 'a'
            }
        }
    }
}
