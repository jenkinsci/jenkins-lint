node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        def a = TOKEN
        if (kind) {
            a = 'x'
        } else {
            error 'no kind'
        }
        sh "a ${a}"
        def b = TOKEN
        try {
            b = 'x'
        } catch (e) {
            throw e
        } finally {
            echo 'done'
        }
        sh "b ${b}"
        def c = TOKEN
        try {
            make(c)
        } finally {
            c = ''
        }
        sh "c ${c}"
        def d = ''
        switch (kind) {
            case 'x': {
                d = TOKEN
                break
            }
            case 'y':
                sh "d ${d}"
        }
        def e = TOKEN
        synchronized (this) {
            e = 'x'
        }
        sh "e ${e}"
        [name: TOKEN].each { key, value -> sh "f ${key}" }
        [TOKEN].each { ['x', 'y'].each { sh "g ${it}" } }
    }
}
