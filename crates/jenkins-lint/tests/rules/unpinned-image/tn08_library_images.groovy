class Build implements Serializable {
    def script

    def run() {
        script.docker.build('org/app')
        script.docker.image('org/app').inside { }
        script.docker.image('org/web').push()
        script.docker.image('org/web').tag('test')
        script.withDockerContainer(image: 'org/app') { }
        script.sh 'docker build -t org/tests .'
        script.docker.image('org/tests').inside { }
        other.docker.image('unrelated').inside { }
        other.withDockerContainer('unrelated') { }
    }
}
