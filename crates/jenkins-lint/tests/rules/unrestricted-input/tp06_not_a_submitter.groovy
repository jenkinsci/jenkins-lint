// submitterParameter only records who approved.
node {
    input message: 'Proceed?', submitterParameter: 'APPROVER'
    input([message: 'Proceed?'])
}
