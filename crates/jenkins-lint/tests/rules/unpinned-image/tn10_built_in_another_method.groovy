class Build implements Serializable {
    def script

    def run() {
        buildImage()
        script.docker.image('org/app').inside { }
        script.docker.image('org/web').inside { }
    }

    def buildImage() {
        script.docker.build('org/app')
    }
}

node {
    docker.build('org/web')
    new Build(script: this).run()
}
