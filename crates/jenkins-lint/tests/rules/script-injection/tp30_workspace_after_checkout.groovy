// What the checked-out repository holds: shown by auditor.
node {
    checkout scm
    def version = readFile('version.txt').trim()
    sh "docker tag app:latest app:${version}"
    def author = sh(script: 'git -C repo log -1 --format=%an', returnStdout: true).trim()
    sh "echo Built by ${author}"
}
