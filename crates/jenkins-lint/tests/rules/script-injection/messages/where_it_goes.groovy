node {
    sh "echo ${env.CHANGE_TITLE}"
    bat "echo ${env.CHANGE_TITLE}"
    powershell "echo ${env.CHANGE_TITLE}"
    pwsh "echo ${env.CHANGE_TITLE}"
    docker.build('app', "--build-arg TITLE=${env.CHANGE_TITLE} .")
    docker.image('app').run("-e TITLE=${env.CHANGE_TITLE}")
    docker.image('app').withRun("-e TITLE=${env.CHANGE_TITLE}") {
    }
}
