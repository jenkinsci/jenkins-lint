import groovy.transform.Field

static @Field List names = []

def total(add = { a, b -> a + b }) {
    add(1, 2)
}

pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    { -> echo 'called' }()
                    def parts = 'a=b'.split(/=/)
                    echo parts[0]
                    def key = 'name'
                    print((key): parts[1])
                    def field = parts?.@length
                    if ((key = 'x')) {
                        echo key
                    }
                    print [:]
                }
            }
        }
    }
}
