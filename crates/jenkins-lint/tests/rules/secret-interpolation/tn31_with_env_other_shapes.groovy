node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        withEnv(["1A=${TOKEN}", "A B=${TOKEN}", "none ${TOKEN}", TOKEN + '=x']) {
            sh "echo ${env.A}"
        }
    }
}
