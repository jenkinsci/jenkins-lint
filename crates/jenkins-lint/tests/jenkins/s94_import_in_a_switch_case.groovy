switch (1) {
    case 1:
        import groovy.json.JsonOutput
        break
}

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
