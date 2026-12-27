pipeline {
    agent any
    parameters {
        choice(name: 'TARGET', choices: ['test', 'prod'])
    }
    triggers {
        parameterizedCron(env.BRANCH_NAME == 'main' ? 'H 1 * * * % TARGET=nightly' : '')
    }
    stages {
        stage('Deploy') {
            when {
                expression { params.TARGET == 'nightly' }
            }
            steps {
                sh 'make deploy'
            }
        }
    }
}
