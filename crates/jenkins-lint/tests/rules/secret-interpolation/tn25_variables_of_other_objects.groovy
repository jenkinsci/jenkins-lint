node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        def config = load 'config.groovy'
        sh "echo ${config.TOKEN} ${config.env.TOKEN} ${config.params.TOKEN}"
    }
}
