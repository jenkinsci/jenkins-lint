class Deploy implements Serializable {
    def steps

    def run(builder) {
        steps.node('linux') {
            steps.sh 'make deploy'
        }
        builder.node('built-in') { }
        steps.agent {
            label 'built-in'
        }
        // jenkins-lint: ignore[controller-execution] intentional controller job
        steps.node('built-in') { }
    }
}
