// The step takes its arguments as a Map too.
node {
    input([message: 'Proceed?', submitter: 'release-managers'])
    def gate = [message: 'Proceed?', submitter: 'release-managers']
    input(gate)
}
