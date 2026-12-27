job('build') {
    parameters { stringParam('A', 'b') }
    triggers { scm('H/5 * * * *') }
    steps { shell('make') }
}
