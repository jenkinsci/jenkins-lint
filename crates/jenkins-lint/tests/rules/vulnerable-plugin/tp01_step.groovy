pipeline {
    agent any
    stages {
        stage('Deploy') {
            steps {
                openshiftBuild bldCfg: 'frontend'
            }
        }
    }
}
