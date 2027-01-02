def title() {
    return env.CHANGE_TITLE
}

// The value of the last statement.
def branch() {
    env.CHANGE_BRANCH.toLowerCase()
}

def quoted(String text) {
    return "'" + text + "'"
}

node {
    sh "echo ${title()}"
    def name = branch()
    sh "git checkout ${name}"
    sh 'echo ' + quoted(env.CHANGE_TITLE)
}
