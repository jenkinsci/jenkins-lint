def xvnc(Closure body) {
    wrap([$class: 'Xvfb']) { body() }
}

node {
    xvnc { sh 'make ui-test' }
}
