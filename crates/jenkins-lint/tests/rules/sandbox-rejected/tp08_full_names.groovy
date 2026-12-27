import java.io.File

node {
    def a = new File('a')
    def b = new java.io.File('b')
    def c = java.io.File.createTempFile('c', '.log')
    def d = java.lang.System.getenv('HOME')
    java.lang.Runtime.getRuntime().exec('make')
    def e = hudson.model.Hudson.instance
    def f = Jenkins?.instance
    def g = currentBuild?.rawBuild
}
