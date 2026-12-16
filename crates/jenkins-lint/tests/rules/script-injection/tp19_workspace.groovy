node {
    checkout scm
    def version = readFile('version.txt').trim()
    sh "docker tag app:latest app:${version}"

    def author = sh(script: 'git log -1 --format=%an', returnStdout: true).trim()
    sh "echo Built by ${author}"

    def count = readFile('count.txt').trim().toInteger()
    sh "make -j${count}"

    def patch = sh(script: 'git show --format=%H HEAD', returnStdout: true)
    sh "echo ${patch}"
}
