node {
    withCredentials([string(credentialsId: 'deploy-token', variable: 'TOKEN')]) {
        def cfg = [password: TOKEN, user: 'bob']
        sh "deploy --user ${cfg.user}"
        cfg.password = 'changeme'
        sh "deploy --password ${cfg.password}"
    }
}
