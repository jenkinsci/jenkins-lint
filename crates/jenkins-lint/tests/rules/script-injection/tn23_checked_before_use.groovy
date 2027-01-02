// Only text that is safe in a shell gets past each check.
node {
    if (!(params.VERSION ==~ /[a-z0-9.]+/)) {
        error 'Not a version'
    }
    sh "make ${params.VERSION}"

    if (env.CHANGE_TARGET in ['main', 'develop']) {
        sh "git fetch origin ${env.CHANGE_TARGET}"
    }

    def region = params.REGION
    if (region != 'eu' && region != 'us') {
        throw new Exception('Unknown region')
    }
    sh "deploy --region ${region}"

    assert params.BUILD ==~ /\d+/
    def archive = "app-${params.BUILD}.tgz"
    sh "tar xf ${archive}"

    if (!params.TAG.matches('v[0-9]+')) {
        return
    }
    sh "git checkout ${params.TAG}"
}
