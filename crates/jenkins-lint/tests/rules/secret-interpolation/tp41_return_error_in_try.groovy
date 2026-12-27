node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        def value = 'a'
        try {
            if (env.STOP) {
                value = TOKEN
                return error('stop')
            }
            value = 'b'
        } catch (e) {
            sh "curl -u ${value} https://example.com"
        }
    }
}
