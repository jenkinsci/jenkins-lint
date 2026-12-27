// echo and error return at once, which @NonCPS code can call.
@NonCPS
def log(m) {
    echo m
    error 'x'
}
