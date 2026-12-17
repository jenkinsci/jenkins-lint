def notify(String title) {
    sh "echo ${title}"
}

def outer(String branch) {
    inner(branch)
}

def inner(String b) {
    sh "git push origin ${b}"
}

node {
    notify(env.CHANGE_TITLE)
    outer(env.CHANGE_BRANCH)
}
