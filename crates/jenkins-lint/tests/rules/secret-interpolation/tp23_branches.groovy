node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        def a = ''
        if (kind) {
            a = TOKEN
        } else {
            a = 'none'
        }
        sh "a ${a}"
        def b = ''
        switch (kind) {
            case 'x':
            case 'y':
                b = TOKEN
                break
            default:
                b = 'none'
        }
        sh "b ${b}"
        def c = ''
        try {
            c = TOKEN
        } catch (e) {
            c = 'none'
        }
        sh "c ${c}"
        [TOKEN].each { sh "d ${it}" }
    }
}
def pick() {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        if (kind) {
            env.PICKED = "x ${TOKEN}"
            return
        }
    }
}
node {
    pick()
    sh "e ${env.PICKED}"
}
