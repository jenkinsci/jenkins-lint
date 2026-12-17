node {
    def meta = [title: env.CHANGE_TITLE, branch: 'main']
    sh "echo ${meta.title}"
    sh "echo ${meta.branch}"
}
