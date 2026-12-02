node {
    def runner = new Runner()
    runner.execute()
    def task = load 'task.groovy'
    task.execute('build')
    def instance = config.instance
    def build = myBuild.raw
    echo "${instance} ${build}"
}
