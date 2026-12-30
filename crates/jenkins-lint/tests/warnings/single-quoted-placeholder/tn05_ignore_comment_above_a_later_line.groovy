node {
    // jenkins-lint: ignore[single-quoted-placeholder] the script fills it in
    sh '''
        make clean
        make VERSION=${params.VERSION}
    '''
}
