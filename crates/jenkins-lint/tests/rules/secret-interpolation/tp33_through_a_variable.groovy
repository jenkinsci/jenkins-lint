node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        def plus = TOKEN
        sh 'curl -u ' + plus + ' https://example.com'
        def formatted = TOKEN
        sh String.format('curl -u %s https://example.com', formatted)
        sh 'curl -u '.concat(formatted)
    }
}
