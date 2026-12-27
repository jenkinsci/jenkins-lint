// The steps are in a method that is not @NonCPS.
@NonCPS
def parse(text) {
    new groovy.json.JsonSlurperClassic().parseText(text)
}

def build() {
    sh 'make'
}
