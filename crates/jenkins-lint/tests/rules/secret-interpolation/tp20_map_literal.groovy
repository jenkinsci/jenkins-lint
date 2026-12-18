def deploy(Map o) {
    sh "deploy --password ${o.password}"
}

node {
    withCredentials([string(credentialsId: 'deploy-token', variable: 'TOKEN')]) {
        def cfg = [password: TOKEN, user: 'bob']
        sh "deploy --user ${cfg.user} --password ${cfg.password}"
        sh "deploy --password ${cfg['password']}"
        deploy(cfg)
        deploy([password: TOKEN])

        def opts = [:]
        opts.password = TOKEN
        sh "deploy --password ${opts.password}"
    }
}
