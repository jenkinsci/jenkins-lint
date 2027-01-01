pipeline {
    agent any
    triggers {
        pollSCM(scmpoll_spec: '@midnight', ignorePostCommitHooks: true)
        cron([spec: 'H 1 * * *'])
    }
    stages {
        stage('S') {
            steps {
                git([url: 'https://example.com/a.git', branch: 'main'])
                sh([script: 'ls', returnStdout: true])
                sleep "${env.WAIT}"
                timeout(time: "${env.LIMIT}", unit: 'MINUTES') {
                    echo([1, 2])
                    echo 1.5
                }
            }
        }
    }
}
