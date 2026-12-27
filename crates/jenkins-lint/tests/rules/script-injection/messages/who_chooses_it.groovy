properties([
    parameters([string(name: 'VERSION'), choice(name: 'TARGET', choices: ['a', 'b'])]),
    pipelineTriggers([
        GenericTrigger(
            genericVariables: [
                [key: 'BODY', value: '$.comment.body'],
                [key: 'NUMBER', value: '$.pull_request.number'],
                [key: 'FILTERED', value: '$.comment.id', regexpFilter: '[^0-9]']
            ],
            token: 'open'
        )
    ])
])
node {
    checkout scm
    sh "echo ${params.VERSION}"
    sh "echo ${params.TARGET}"
    sh "echo ${params.OTHER}"
    sh "echo ${env.CHANGE_AUTHOR_EMAIL}"
    sh "echo ${env.CHANGE_AUTHOR}"
    sh "echo ${env.BRANCH_NAME}"
    sh "echo ${env.ghprbPullLongDescription}"
    sh "echo ${env.GERRIT_CHANGE_COMMIT_MESSAGE}"
    sh "echo ${BODY} ${NUMBER} ${FILTERED}"
    sh "echo ${readFile('VERSION')}"
    def subject = sh(returnStdout: true, script: 'git log -1 --pretty=%s')
    sh "echo ${subject}"
    def title = env.CHANGE_TITLE
    sh "echo ${title}"
    withEnv(["TITLE=${env.CHANGE_TITLE}"]) {
        sh "echo ${env.TITLE}"
    }
}
