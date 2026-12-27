properties([
    parameters([
        choice(name: 'TARGET', choices: ['test', 'prod']),
        choice(name: 'TARGET', choices: ['staging'])
    ])
])
node {
    if (params.TARGET == 'staging') {
        sh 'make deploy'
    }
}
