node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        def command = TOKEN
        command += ' https://example.com'
        sh "curl -u ${command}"
        def options = 'none'
        options += TOKEN
        sh "curl -u ${options} https://example.com"
    }
}
