timestamps {
    node {
        stage('a') {
            timeout(5) {
                steps { sh 'make' }
            }
        }
    }
}
