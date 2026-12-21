// The parameters come from elsewhere, or the file sets BRANCH_NAME itself.
pipeline {
    agent any
    parameters {
        choice(name: 'ENV', choices: ['dev', 'prod'])
        choice(name: 'TARGET', choices: ['linux', 'windows'])
    }
    environment {
        BRANCH_NAME = "${env.GIT_BRANCH}"
    }
    triggers {
        parameterizedCron('H 2 * * * %TARGET=macos')
    }
    stages {
        stage('Release') {
            when {
                anyOf {
                    expression { params.TARGET == 'macos' }
                    expression { env.BRANCH_NAME == 'origin/main' }
                    expression { params.RUN_ALL == 'true' }
                }
            }
            steps {
                build job: 'deploy', parameters: [string(name: 'ENV', value: 'qa')]
                script {
                    def ok = input message: 'Go?', parameters: [booleanParam(name: 'ENV', defaultValue: false)]
                }
                echo "${params.ENV == 'prod'}"
            }
        }
    }
}
