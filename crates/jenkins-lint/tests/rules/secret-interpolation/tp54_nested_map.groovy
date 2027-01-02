node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        def cfg = [db: [:]]
        cfg.db.password = TOKEN
        sh "migrate --password ${cfg.db.password}"
    }
}
