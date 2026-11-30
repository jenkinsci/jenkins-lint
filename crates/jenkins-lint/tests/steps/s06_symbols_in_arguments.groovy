properties([parameters([string(name: 'A', defaultValue: 'x')])])
node {
    withCredentials([usernamePassword(credentialsId: 'c', usernameVariable: 'U', passwordVariable: 'P')]) {
        sh 'make'
    }
}
