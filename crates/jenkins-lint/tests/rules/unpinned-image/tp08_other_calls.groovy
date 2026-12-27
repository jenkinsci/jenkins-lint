node {
    docker.image('node').pull()
    docker.withRegistry('https://registry.example.com') {
        docker.image("python").inside {
            sh 'pytest'
        }
    }
}
