def build = { String target -> sh "make ${target}" }
node {
    build('all')
}
