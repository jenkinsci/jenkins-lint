pipeline {
    agent any
    parameters {
        booleanParam(name: 'DEPLOY', defaultValue: false)
        booleanParam(name: 'SONAR', defaultValue: true)
    }
    stages {
        stage('Deploy') {
            when { expression { params.DEPLOY == 'true' } }
            steps { sh './deploy.sh' }
        }
        stage('Sonar') {
            when { expression { return params['SONAR'] != "false" } }
            steps { sh './sonar.sh' }
        }
        stage('Notify') {
            steps {
                script {
                    if (params.DEPLOY.equals('true')) {
                        echo 'deployed'
                    }
                }
            }
        }
    }
}
