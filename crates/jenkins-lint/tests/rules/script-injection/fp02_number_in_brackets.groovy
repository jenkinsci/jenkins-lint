// A number, as in $.pull_request.number: only auditor should show it.
properties([pipelineTriggers([
    GenericTrigger(
        tokenCredentialId: 'webhook',
        genericVariables: [[key: 'number', value: '$[\'pull_request\'][\'number\']']]
    )
])])

node {
    sh "build ${number}"
}
