node {
    docker.image($/maven/$).inside {
        sh 'mvn verify'
    }
}
