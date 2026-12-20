node {
    timeout(time: 10, unit: 'MINUTES') {
        sh 'make'
    }
}
