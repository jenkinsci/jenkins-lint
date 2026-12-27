def title() {
    return env.CHANGE_TITLE
}

node {
    sh "echo ${title()}"
}
