def title() {
    return env.CHANGE_TITLE
}

def quoted(String text) {
    return "'" + text + "'"
}

node {
    sh "echo ${title()}"
    sh 'echo ' + quoted(env.CHANGE_TITLE)
}
