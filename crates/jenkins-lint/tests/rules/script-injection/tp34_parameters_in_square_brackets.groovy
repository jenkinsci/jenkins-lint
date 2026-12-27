properties([
    parameters([
        string(name: 'VERSION'),
        [$class: 'TextParameterDefinition', name: 'NOTES'],
        [$class: 'GitParameterDefinition', name: 'BRANCH'],
        choice(name: 'TARGET', choices: ['a', 'b'])
    ])
])
node {
    sh "echo ${params['VERSION']} ${params['NOTES']} ${params['BRANCH']} ${params['TARGET']}"
}
