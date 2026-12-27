node {
    sh label: "Build ${env.CHANGE_TITLE}", script: 'make'
    sh returnStdout: true, label: "Build ${env.CHANGE_TITLE}", script: 'make'
}
