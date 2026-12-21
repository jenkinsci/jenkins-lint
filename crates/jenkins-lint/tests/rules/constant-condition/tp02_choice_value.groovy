properties([
    parameters([
        choice(name: 'ENV', choices: ['dev', 'staging', 'prod']),
        choice(name: 'ARCH', choices: 'amd64\narm64'),
    ])
])

node('linux') {
    if (params.ENV == 'production') {
        sh './release.sh'
    }
    if (params.ARCH != 'x86') {
        echo 'cross build'
    }
}
