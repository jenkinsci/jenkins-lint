node {
    def title = env.CHANGE_TITLE
    sh "echo '${title.replace("'", "'\\''")}'"
    sh "echo '${title.replace("'", "'\"'\"'")}'"
    sh "echo '${title.replaceAll('[^A-Za-z0-9]', '_')}'"
    sh "echo '${URLEncoder.encode(title, 'UTF-8')}'"
    sh "echo '${java.net.URLEncoder.encode(title, 'UTF-8')}'"
}
