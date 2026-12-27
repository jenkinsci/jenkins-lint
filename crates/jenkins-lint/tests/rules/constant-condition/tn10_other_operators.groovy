pipeline {
    agent any
    parameters {
        choice(name: 'TARGET', choices: ['test', 'prod'])
        booleanParam(name: 'DEPLOY')
    }
    stages {
        stage('Deploy') {
            when {
                expression { params.TARGET > 'staging' || params.TARGET + 'x' || (params.DEPLOY ?: 'yes') }
            }
            steps {
                sh 'make deploy'
            }
        }
    }
}
