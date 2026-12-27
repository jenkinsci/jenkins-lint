class Gate implements Serializable {
    def steps

    def approve() {
        steps.input 'Deploy to production?'
    }
}
