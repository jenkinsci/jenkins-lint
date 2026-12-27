node {
    withEnv(['A=1']) { sh 'make' }
    properties([parameters([string(name: 'A')])])
    input 'Go?'
}
