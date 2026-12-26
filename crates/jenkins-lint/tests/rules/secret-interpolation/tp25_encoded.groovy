withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
    def a = URLEncoder.encode(TOKEN, 'UTF-8')
    sh "git push https://x:${a}@example.org/r"
    def b = groovy.json.JsonOutput.toJson([token: TOKEN])
    sh "curl -d '${b}' example.org"
}
