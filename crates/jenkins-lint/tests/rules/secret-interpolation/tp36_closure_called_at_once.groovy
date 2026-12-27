node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        { secret -> sh "curl -u ${secret} https://example.com" }(TOKEN)
        ({ secret -> sh "curl -u ${secret} https://example.com" })(TOKEN)
    }
}
