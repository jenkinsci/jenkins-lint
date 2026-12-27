node {
    def jobs = Jenkins.instance.allItems
    def item = jenkins.model.Jenkins.getInstance()
    currentBuild.rawBuild.delete()
    def text = new File('VERSION').text
    File.createTempFile('a', 'b')
    System.getenv('HOME')
    System.getProperty('user.name')
    System.exit(1)
    System.out.println('building')
    'git rev-parse HEAD'.execute()
    "git show ${env.GIT_COMMIT}".execute()
    ['ls', '-l'].execute()
    Runtime.getRuntime().exec('make')
}
