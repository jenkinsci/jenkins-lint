class Gate implements Serializable {
    def steps

    def approve() {
        steps.input 'Deploy to production?'
        this.steps.input(message: 'Release?')
        def opts = [message: 'Continue?']
        steps.input(opts)
    }

    static class Inner {
        def script

        def confirm() {
            script.input message: 'Proceed?', submitter: ''
        }
    }
}
