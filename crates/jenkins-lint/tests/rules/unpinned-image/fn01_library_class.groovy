// src/com/example/Build.groovy, which gets the pipeline as `script`.
class Build implements Serializable {
    def script

    def run() {
        script.docker.image('maven').inside {
            script.sh 'mvn verify'
        }
    }
}
