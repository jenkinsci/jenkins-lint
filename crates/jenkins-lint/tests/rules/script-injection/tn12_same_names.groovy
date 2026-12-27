class Build {
    def steps
    Map params

    def run() {
        steps.sh 'make'
        go(steps.env.CHANGE_TITLE)
    }

    def go(title) {
        steps.sh "make ${params.TARGET}"
    }
}

def call(Map context) {
    node {
        def branch = env.CHANGE_BRANCH
        sh "make ${context.branch}"
        params.HOSTS.split(',').eachWithIndex { host, i -> sh "make shard-${i}" }
    }
}
