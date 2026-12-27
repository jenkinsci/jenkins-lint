node {
    def config = load 'config.groovy'
    sh "echo ${config.CHANGE_TITLE} ${config.env.CHANGE_TITLE} ${config.params.VERSION}"
    config.docker.build("app ${env.CHANGE_TITLE}")
    config.build("app ${env.CHANGE_TITLE}")
}
