node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        def cfg = [:]
        cfg.put('token', TOKEN)
        sh "deploy --token ${cfg.token}"
        def args = ['--token']
        args << TOKEN
        sh "deploy ${args.join(' ')}"
        def more = ['--token']
        more.add(TOKEN)
        sh "deploy ${more.join(' ')}"
    }
}
