pipeline {
    agent any
    parameters {
        booleanParam(name: 'DEPLOY', defaultValue: false)
        choice(name: 'ENV', choices: ['dev', 'prod'])
        string(name: 'VERSION', defaultValue: '1.0')
    }
    stages {
        stage('Deploy') {
            when {
                allOf {
                    expression { params.DEPLOY }
                    expression { params.DEPLOY == true }
                    expression { params.ENV == 'prod' }
                    expression { params.VERSION != 'true' }
                    expression { env.DEPLOY == 'true' }
                    branch 'main'
                    branch 'release-*'
                    branch pattern: 'release/.*', comparator: 'REGEXP'
                    branch 'v1.*'
                    tag 'v*'
                    equals expected: true, actual: params.DEPLOY
                }
            }
            steps { sh './deploy.sh' }
        }
    }
}
