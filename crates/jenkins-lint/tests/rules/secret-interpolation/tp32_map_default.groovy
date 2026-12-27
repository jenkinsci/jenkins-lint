node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        def cfg = [token: TOKEN]
        sh "a ${cfg.get('token')}"
        sh "b ${cfg.getOrDefault('token', '')}"
        sh "c ${cfg.get('other', TOKEN)}"
        def both = cfg ?: [:]
        sh "d ${both.token}"
    }
}
