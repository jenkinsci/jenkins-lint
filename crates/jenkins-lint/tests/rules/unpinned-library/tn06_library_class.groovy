class Loader implements Serializable {
    def steps

    def load(catalog) {
        steps.library 'shared@v1.4.0'
        steps.library identifier: 'sct@snapshot', retriever: steps.legacySCM(steps.scm)
        catalog.library 'shared@main'
        // jenkins-lint: ignore[unpinned-library] testing library branch
        steps.library 'shared@main'
    }
}
