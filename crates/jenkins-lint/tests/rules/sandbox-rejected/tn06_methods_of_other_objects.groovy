node {
    def config = load 'config.groovy'
    config.getInstance()
    config.get('name')
    config.instance
    config.getenv('HOME')
    config.getProperty('name')
    config.exit(1)
    config.getRuntime()
    config.createTempFile('a', 'b')
    config.listRoots()
    config.out
    config.err
    config.execute()
    def command = 'make'
    command.execute()
}
