node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        def value = 'none'
        if (env.LOGIN) {
            value = TOKEN
            switch (env.KIND) {
                case 'a':
                    return
                default:
                    return
            }
        }
        sh "curl -u ${value} https://example.com"
    }
}
