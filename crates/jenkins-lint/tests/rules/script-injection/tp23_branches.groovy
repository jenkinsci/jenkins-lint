node {
    if (kind) {
        env.TAG_NAME = params.VERSION
    }
    sh "a ${env.TAG_NAME}"
    def b = 'x'
    try {
        b = params.VERSION
        make()
    } catch (e) {
        throw e
    } finally {
        sh "b ${b}"
    }
    def c = env.CHANGE_TITLE
    if (kind) {
        c = [name: params.VERSION]
    }
    sh "c ${c}"
}
