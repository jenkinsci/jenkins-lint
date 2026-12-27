node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        def tool = load 'tool.groovy'
        tool.run(TOKEN)
        tool.withRun(TOKEN) {
        }
        tool.build('app', TOKEN)
    }
}
