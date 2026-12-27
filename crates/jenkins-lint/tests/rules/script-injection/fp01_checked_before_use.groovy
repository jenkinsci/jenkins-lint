// Only letters, digits and dots get past the check.
node {
    if (!(params.VERSION ==~ /[a-z0-9.]+/)) {
        error 'Not a version'
    }
    sh "make ${params.VERSION}"
}
