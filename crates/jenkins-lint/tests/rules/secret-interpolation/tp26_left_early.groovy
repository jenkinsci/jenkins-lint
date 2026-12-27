node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        def a = ''
        stage('A') {
            if (kind) {
                a = TOKEN
                return
            }
        }
        sh "a ${a}"
        def b = ''
        for (x in xs) {
            if (x) {
                b = TOKEN
                break
            }
        }
        sh "b ${b}"
        def c = ''
        switch (kind) {
            case 'x':
                c = TOKEN
            case 'y':
            case 'z':
                sh "c ${c}"
        }
        def d = ''
        catchError {
            d = TOKEN
            if (kind) {
                error 'no'
            }
            d = ''
        }
        sh "d ${d}"
        def e = [:]
        if (kind) {
            e = new Config(TOKEN)
        }
        sh "e ${e.key}"
        def f = ''
        try {
            f = TOKEN
            if (kind) {
                throw new Exception()
            }
            f = ''
        } catch (ex) {
            sh "f ${f}"
        }
    }
}
node {
    env.KEY = params.TOKEN
    if (kind) {
        withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
            env.KEY = env.TOKEN
        }
    }
    sh "g ${env.KEY}"
}
