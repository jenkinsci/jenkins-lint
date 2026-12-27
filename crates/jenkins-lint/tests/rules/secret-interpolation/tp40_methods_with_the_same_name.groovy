def login(String user, String password) {
    sh "curl -u ${user}:${password} https://example.com"
}

def login(String password) {
    echo 'nothing runs'
}

def login(Map options, String url, String password) {
    sh "curl -u ${password} ${url}"
}

node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        login('ci', TOKEN)
        login(TOKEN)
        login(retries: 3, 'https://example.com', TOKEN)
    }
}
