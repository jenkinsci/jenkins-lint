@NonCPS
def jobNames() {
    def names = Jenkins.instance.getAllItems(Job).collect { it.fullName }
    names.join(', ')
}

node {
    echo jobNames()
}
