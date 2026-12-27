@NonCPS
def publish(List names) {
    for (n in names) {
        if (n) {
            archiveArtifacts "${n}.jar"
        }
    }
    try {
        sleep 5
    } finally {
        bat 'clean.cmd'
    }
}
