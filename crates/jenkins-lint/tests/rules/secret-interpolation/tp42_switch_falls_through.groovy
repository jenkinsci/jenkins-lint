node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        def value = 'none'
        switch (env.KIND) {
            case 'a':
                value = TOKEN
            case 'b':
                sh "curl -u ${value} https://example.com"
                value = 'none'
                break
            case 'c':
                value = TOKEN
                break
            case 'd':
                value = 'none'
        }
        sh "curl -u ${value} https://example.com"
    }
}
