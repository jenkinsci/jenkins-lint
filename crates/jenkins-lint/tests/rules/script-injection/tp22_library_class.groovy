class Build {
    def script
    def run() {
        script.sh "git checkout ${script.env.CHANGE_BRANCH}"
        script.sh "make ${script.params.TARGET}"
        script.params.HOSTS.split(',').each { host -> script.sh "ping ${host}" }
    }
}
