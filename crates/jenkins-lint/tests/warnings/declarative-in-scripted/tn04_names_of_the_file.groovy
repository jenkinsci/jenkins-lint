def environment(Closure c) {
    withEnv(['A=1'], c)
}
def steps = { body -> body() }

node {
    environment { sh 'make' }
    steps { sh 'make' }
    config.options { sh 'make' }
}
