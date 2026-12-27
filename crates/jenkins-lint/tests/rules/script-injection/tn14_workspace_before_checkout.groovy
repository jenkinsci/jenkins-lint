// The workspace holds nobody's repository yet.
node {
    def version = readFile('version.txt').trim()
    sh "docker tag app:latest app:${version}"
    checkout scm
}
