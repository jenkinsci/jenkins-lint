// Through a method of its own, into another step.
def call(Map config) {
    upload(config.token)
}

def upload(t) {
    deploy.toProd(t)
}
