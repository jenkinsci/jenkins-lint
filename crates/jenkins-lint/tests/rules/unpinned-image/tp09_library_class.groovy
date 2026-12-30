// src/com/example/Build.groovy, which gets the pipeline as `script`.
class Build implements Serializable {
    def script

    def run() {
        script.docker.image('maven').inside {
            script.sh 'mvn verify'
        }
    }
}

class Deploy {
    def steps

    def run() {
        steps.docker.build('org/deploy')
        steps.docker.image('org/deploy').pull()
        steps.withDockerContainer(args: '-u root', image: 'node:22') { }
    }
}
