node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        def (user, pass) = ['bob', TOKEN]
        sh "deploy --token ${pass}"
    }
}
