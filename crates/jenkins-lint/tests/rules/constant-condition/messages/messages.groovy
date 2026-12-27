pipeline {
    agent any
    parameters {
        booleanParam(name: 'DEPLOY')
        choice(name: 'TARGET', choices: ['test', 'prod'])
    }
    stages {
        stage('Deploy') {
            when {
                anyOf {
                    expression { params.DEPLOY == 'true' }
                    expression { params.DEPLOY != 'false' }
                    expression { params.TARGET == 'production' }
                    expression { env.BRANCH_NAME == 'origin/main' }
                    branch 'refs/heads/main'
                    branch '*/main'
                    branch 'release/.*'
                    branch '(main|develop)'
                    tag 'refs/tags/v1'
                }
            }
            steps {
                sh 'make deploy'
            }
        }
    }
}
