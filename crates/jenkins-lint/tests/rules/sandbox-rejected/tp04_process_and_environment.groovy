node {
    def home = System.getenv('HOME')
    def all = System.getenv()
    def user = System.getProperty('user.name')
    def branch = 'git rev-parse --abbrev-ref HEAD'.execute().text
    def files = ['ls', '-l'].execute()
    Runtime.getRuntime().exec('make')
}
