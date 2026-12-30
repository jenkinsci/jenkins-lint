class Build implements Serializable {
    def script

    def run() {
        script.docker.image('org/app').inside { }
        script.docker.build('org/app')
    }
}
