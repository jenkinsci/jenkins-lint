def words() {
    return env.CHANGE_TITLE.split(' ').size()
}

def encoded() {
    return URLEncoder.encode(env.CHANGE_TITLE, 'UTF-8')
}

node {
    sh "echo ${words()} ${encoded()}"
}
