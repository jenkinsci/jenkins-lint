// None of these checks keeps shell syntax out of the step.
node {
    if (!(params.VERSION ==~ /.+/)) {
        error 'No version'
    }
    sh "make ${params.VERSION}"

    if (params.NAME =~ /[a-z]+/) {
        sh "greet ${params.NAME}"
    }

    if (!(params.TAG ==~ /v[0-9]+/)) {
        echo 'Not a release tag'
    }
    sh "git checkout ${params.TAG}"

    if (params.REGION == 'eu') {
        sh 'deploy --region eu'
    } else {
        sh "deploy --region ${params.REGION}"
    }

    def target = params.TARGET
    if (!(target ==~ /\w+/)) {
        error 'Bad target'
    }
    target = params.OTHER
    sh "make ${target}"

    stage('Check') {
        if (!(params.BUILD ==~ /\d+/)) {
            return
        }
    }
    sh "fetch ${params.BUILD}"
}
