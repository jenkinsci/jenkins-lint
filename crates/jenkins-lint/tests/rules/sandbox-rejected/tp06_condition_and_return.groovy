def startedByUser() {
    return currentBuild.rawBuild.getCause(hudson.model.Cause$UserIdCause) != null
}

node('linux') {
    if (currentBuild.rawBuild.getCauses().isEmpty()) {
        echo 'no cause'
    }
}
