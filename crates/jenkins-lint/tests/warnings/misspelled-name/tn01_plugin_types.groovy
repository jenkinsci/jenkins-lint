pipeline {
    agent any
    options {
        timeout(time: 1, unit: 'HOURS')
        timestamps()
        ansiColor('xterm')
        lock('db')
        gitLabConnection('gitlab')
        skipDefaultCheckout()
    }
    triggers {
        cron('H 1 * * *')
        githubPush()
        parameterizedCron('H 1 * * * %A=b')
        GenericTrigger(token: 'x')
    }
    parameters {
        string(name: 'A', defaultValue: 'x')
        gitParameter(name: 'BRANCH', type: 'PT_BRANCH')
        extendedChoice(name: 'E', type: 'PT_CHECKBOX', value: 'a,b')
    }
    tools {
        maven 'm3'
        terraform 'tf'
        jfrog 'cli'
    }
    stages {
        stage('Build') {
            steps {
                echo 'x'
            }
        }
    }
}
