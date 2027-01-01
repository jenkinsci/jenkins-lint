def report() {
    import groovy.json.JsonOutput
    return JsonOutput.toJson([a: 1])
}

pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                echo report()
            }
        }
    }
}
