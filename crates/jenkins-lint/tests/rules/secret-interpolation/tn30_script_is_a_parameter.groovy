def install(Map script) {
    sh "curl ${script.TOKEN}"
}

node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        install(TOKEN: 'none')
    }
}
