def pipeline(Closure c) {
    c()
}
node {
    pipeline { echo 'x' }
}
