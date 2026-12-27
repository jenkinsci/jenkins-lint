// Request parameters and headers of a webhook, and fields with a fixed format.
properties([pipelineTriggers([
    GenericTrigger(
        tokenCredentialId: 'webhook',
        genericVariables: [
            [key: 'title', value: '$.pull_request.title'],
            [key: 'sha', value: '$.checkout_sha'],
            [key: 'number', value: '$.pull_request.number'],
            [key: 'project', value: '$.project_id'],
        ],
        genericRequestVariables: [[key: 'ref', regexpFilter: '']],
        genericHeaderVariables: [[key: 'X-Event-Key', regexpFilter: '']]
    )
])])

node {
    sh "build ${title}"
    sh "build ${sha} ${number} ${project}"
    sh "build ${ref} ${ref_0} ${x_event_key}"
}
