class Gate implements Serializable {
    def steps

    def approve(parser) {
        steps.input(message: 'Deploy to production?', submitter: 'release-managers')
        def gate = [message: 'Deploy?', submitter: 'release-managers']
        steps.input(gate)
        parser.input('not a pipeline step')
        // jenkins-lint: ignore[unrestricted-input] confirmation only
        steps.input 'Continue?'
    }
}
