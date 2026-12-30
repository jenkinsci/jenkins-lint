// A Map variable that the file uses for anything but input, or whose name a
// parameter shares, may not hold the submitter when input gets it.
def approve(Map args) {
    input(args)
}

node {
    def args = [message: 'Proceed?', submitter: 'ops']
    input(args)
    approve([message: 'Proceed?'])

    def merged = [message: 'Proceed?', submitter: 'ops']
    merged << [submitter: '']
    input(merged)

    def replaced = [message: 'Proceed?', submitter: 'ops']
    replaced.replace('submitter', '')
    input(replaced)

    def original = [message: 'Proceed?', submitter: 'ops']
    def copy = original
    copy.submitter = ''
    input(original)

    def defaults = [submitter: '']
    input([message: 'Proceed?', submitter: 'ops', *: defaults])
}
