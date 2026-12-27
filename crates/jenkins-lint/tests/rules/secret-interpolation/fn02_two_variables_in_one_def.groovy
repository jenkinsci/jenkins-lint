node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        def token = TOKEN, target = 'prod'
        sh "deploy --token ${token} ${target}"
        def (user, pass) = ['bob', TOKEN]
        sh "deploy --token ${pass}"
    }
}
