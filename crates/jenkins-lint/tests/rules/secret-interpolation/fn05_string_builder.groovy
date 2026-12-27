node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        def cmd = new StringBuilder('deploy --token ')
        cmd.append(TOKEN)
        sh cmd.toString()
    }
}
