node {
    def title = env.CHANGE_TITLE
    sh "echo '${title.replace("'", '')}x'"
    sh "echo '${title.replace('a', 'b')}'"
    sh "echo '${title.replace('[^A-Za-z0-9]', '')}'"
    sh "echo '${title.replaceAll('[^A-Za-z0-9]', '$')}'"
    sh "echo '${title.replaceAll("'", "x")}'"
    sh "echo '${codec.encode(title)}'"
    sh "echo '${title.trim()}'"
}
