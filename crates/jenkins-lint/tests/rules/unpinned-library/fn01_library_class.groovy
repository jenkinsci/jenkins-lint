class Loader implements Serializable {
    def steps

    def load() {
        steps.library 'shared@main'
    }
}
