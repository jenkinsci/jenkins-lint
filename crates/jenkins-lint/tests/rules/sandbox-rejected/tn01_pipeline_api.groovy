node {
    def text = readFile 'VERSION'
    writeFile file: 'report.txt', text: text
    if (fileExists('build.log')) {
        echo env.HOME
    }
    currentBuild.result = 'UNSTABLE'
    def causes = currentBuild.getBuildCauses('hudson.model.Cause$UserIdCause')
    echo "${causes} ${currentBuild.changeSets.size()}"
    def url = new URL('https://example.com')
    echo url.host
}
