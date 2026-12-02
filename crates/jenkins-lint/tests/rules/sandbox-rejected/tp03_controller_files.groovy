node {
    checkout scm
    def version = new File("${env.WORKSPACE}/VERSION").text
    def out = new java.io.FileWriter('report.txt')
    def tmp = File.createTempFile('build', '.log')
    echo version
}
