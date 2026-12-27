node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        def a = TOKEN
        if (kind) {
            a = 'x'
        } else {
            a = 'y'
        }
        sh "a ${a}"
        def b = 'x'
        if (kind) {
            b = TOKEN
            return
        }
        sh "b ${b}"
    }
}
