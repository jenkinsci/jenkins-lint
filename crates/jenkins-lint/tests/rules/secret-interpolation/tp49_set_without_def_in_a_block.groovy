// Without def, a variable set in a branch or a method is still set after it.
node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        if (params.DRY_RUN) {
            auth = ''
        } else {
            auth = "--token ${TOKEN}"
        }
        sh "deploy ${auth}"
        prepare(TOKEN)
        sh "curl ${header} https://example.com"
    }
}

def prepare(String token) {
    header = "-H 'Authorization: ${token}'"
}
