// The annotation on the line of the method, in a Declarative file.
pipeline {
    agent any
    stages {
        stage('Tag') {
            steps {
                script { tag() }
            }
        }
    }
}

@NonCPS private static String tag() {
    readFile('VERSION').trim()
}
