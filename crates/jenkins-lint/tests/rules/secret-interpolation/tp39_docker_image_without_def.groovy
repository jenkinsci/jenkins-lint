node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        image = docker.build('app', "--build-arg TOKEN=${TOKEN} .")
        image.run("-e TOKEN=${TOKEN}")
        image.withRun("-e TOKEN=${TOKEN}") {
            sh 'make'
        }
    }
}
