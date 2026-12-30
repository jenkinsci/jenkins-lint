node {
    def zipName = params.NAME
    sh "unzip ${zipName}"
    def path = params.DIR
    sh "ls ${path}"
    def workspace = params.DIR
    sh "ls ${workspace}"
    def branchName = params.BRANCH
    sh "git checkout ${branchName}"
}
