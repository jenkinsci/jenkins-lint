pipeline {
    agent any
    parameters {
        booleanParam(name: 'DEPLOY')
        choice(name: 'TARGET', choices: ['test', 'prod'])
    }
    stages {
        stage('Deploy') {
            when {
                expression { params.DEPLOY.equals('true') }
            }
            steps {
                script {
                    if (params.TARGET.equals('production')) {
                        sh 'make deploy'
                    }
                }
            }
        }
    }
}
