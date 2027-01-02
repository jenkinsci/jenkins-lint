class Loader implements Serializable {
    def steps

    def load(String branch) {
        steps.library 'shared@main'
        def utils = this.steps.library('utils@develop').com.example.Utils
        steps.library 'unversioned'
        steps.library "dynamic@${branch}"
    }

    static class Inner {
        def script

        def load() {
            script.library identifier: 'deploy@main', retriever: script.modernSCM(
                [$class: 'GitSCMSource', remote: 'https://example.com/deploy.git'])
        }
    }
}
