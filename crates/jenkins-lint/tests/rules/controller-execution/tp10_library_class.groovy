// src/com/example/Deploy.groovy, which gets the pipeline as `steps`.
class Deploy implements Serializable {
    def steps

    def run() {
        steps.node('built-in') {
            steps.sh 'make deploy'
        }
        this.steps.node(label: 'master') { }
    }

    static class Helper {
        def script

        def run() {
            script.node('linux || master') { }
        }
    }
}
