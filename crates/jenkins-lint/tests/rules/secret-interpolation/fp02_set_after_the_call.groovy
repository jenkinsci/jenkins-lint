// A method below is walked once, with what the variable holds at the end.
node {
    cmd = 'make all'
    build()
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        cmd = "token=${TOKEN}"
        httpRequest url: 'https://example.com', requestBody: cmd
    }
}

def build() {
    sh "${cmd}"
}
