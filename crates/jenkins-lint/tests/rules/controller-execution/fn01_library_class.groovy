// src/com/example/Deploy.groovy, which gets the pipeline as `steps`.
class Deploy implements Serializable {
    def steps

    def run() {
        steps.node('built-in') {
            steps.sh 'make deploy'
        }
    }
}
