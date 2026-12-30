node {
    sh '''
        make clean
        make VERSION=${params.VERSION} TARGET=${env.TARGET}
    '''
    sh '''echo ${env.BUILD_ID}
        echo ${env.BUILD_URL}
    '''
}
