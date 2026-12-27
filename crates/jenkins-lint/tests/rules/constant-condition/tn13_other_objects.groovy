pipeline {
    agent any
    parameters {
        booleanParam(name: 'DEPLOY')
    }
    stages {
        stage('Deploy') {
            when {
                expression { config.DEPLOY == 'true' || config['DEPLOY'] == 'true' || config.BRANCH_NAME == 'origin/main' }
            }
            steps {
                sh 'make deploy'
            }
        }
    }
}
