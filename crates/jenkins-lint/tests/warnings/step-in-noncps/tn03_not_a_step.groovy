// A method of another object, and a method of the file.
def sh(c) {
    println c
}

@NonCPS
def own() {
    sh 'make'
}

@NonCPS
def other(runner) {
    runner.archiveArtifacts 'x'
}
