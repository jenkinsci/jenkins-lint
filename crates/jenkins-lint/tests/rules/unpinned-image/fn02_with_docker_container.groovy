node {
    withDockerContainer('maven') {
        sh 'mvn verify'
    }
    withDockerContainer(image: 'node:latest') {
        sh 'npm ci'
    }
}
