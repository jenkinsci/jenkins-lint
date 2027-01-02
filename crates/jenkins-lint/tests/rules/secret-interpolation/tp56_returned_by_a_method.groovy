def login(String user, String password) {
    return "docker login -u ${user} -p ${password}"
}

node {
    withCredentials([usernamePassword(credentialsId: 'hub', usernameVariable: 'USER', passwordVariable: 'PASS')]) {
        sh login('ci', PASS)
        def cmd = login('ci', PASS)
        sh "${cmd} registry.example.com"
    }
}
