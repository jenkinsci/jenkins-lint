node {
    sh '''
        make clean
        make VERSION=${params.VERSION} TARGET=${env.TARGET}
    '''
    sh '''echo ${env.BUILD_ID}
        echo ${env.BUILD_URL}
    '''
    sh '''
        cp $SRC/app.jar \${env.DEST}
    '''
}
