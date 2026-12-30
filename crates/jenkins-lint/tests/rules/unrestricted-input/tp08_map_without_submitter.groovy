// A Map of arguments, in place or in a variable, restricts nothing without a submitter.
node {
    def gate = [message: 'Proceed?', submitter: '']
    input(gate)
    input([message: 'Proceed?', submitter: null])
    def unrestricted = [message: 'Proceed?']
    input unrestricted
}
