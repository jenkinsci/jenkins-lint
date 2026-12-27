node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        def value = TOKEN
        switch (env.KIND) {
            case 'a':
                value = 'a'
                break
            case 'b':
                value = 'b'
                break
            default:
                value = 'c'
        }
        sh "curl -u ${value} https://example.com"
        def other = 'none'
        switch (env.KIND) {
            case 'a':
                other = TOKEN
                break
            case 'b':
                sh "curl -u ${other} https://example.com"
                break
        }
    }
}
