// A Map that is set again, or loses its submitter, restricts nothing.
node {
    def gate = [message: 'Proceed?', submitter: 'release-managers']
    gate = [message: 'Proceed?']
    input(gate)
    def other = [message: 'Proceed?', submitter: 'release-managers']
    other.remove('submitter')
    input other
    def third = [message: 'Proceed?', submitter: 'release-managers']
    third.submitter = ''
    input(third)
}
