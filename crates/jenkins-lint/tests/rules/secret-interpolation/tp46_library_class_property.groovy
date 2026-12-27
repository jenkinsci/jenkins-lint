class Deploy {
    def script

    void run() {
        script.withCredentials([script.string(credentialsId: 'c', variable: 'TOKEN')]) {
            script.sh "curl -u ${script.TOKEN} https://example.com"
            script.sh "curl -u ${script.env.TOKEN} https://example.com"
        }
    }
}
