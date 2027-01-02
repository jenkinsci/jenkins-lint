// The secret is in another key of the Map, and in the other variable.
node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        def cfg = [db: [host: 'db.example.com', password: TOKEN]]
        sh "ping ${cfg.db.host}"
        cfg.cache.password = TOKEN
        sh "ping ${cfg.cache.host}"
        def (user, pass) = ['bob', TOKEN]
        sh "id ${user}"
        def (name, value) = "TOKEN=${TOKEN}".split('=')
        sh "unset ${name}"
    }
}
