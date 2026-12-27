// Both take the argument: which one runs is not known.
def call(String token) {
    sh "$token"
}

def call(Map c) {
    echo c.target
}
