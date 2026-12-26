def destroy(Map config) {
    def params = config
    sh "cd ${params.dir}"
}

def create(Map config) {
    def params = [dir: 'work', region: 'eu'] + config
    sh "cd ${params.dir}"
    def options = config ?: [:]
    sh "cd ${options.dir}"
}

node {
    withCredentials([string(credentialsId: 'deploy-token', variable: 'TOKEN')]) {
        destroy(token: TOKEN, dir: 'work')
        create(token: TOKEN)
        def merged = [dir: TOKEN] + [dir: 'work']
        sh "cd ${merged.dir}"
    }
}
