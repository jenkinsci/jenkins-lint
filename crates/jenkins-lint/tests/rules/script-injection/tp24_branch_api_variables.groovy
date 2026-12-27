// Every variable that multibranch projects and the Git plugin set.
node {
    sh "echo ${env.CHANGE_TITLE}"
    sh "echo ${env.CHANGE_BRANCH}"
    sh "echo ${env.CHANGE_AUTHOR_DISPLAY_NAME}"
    sh "echo ${env.CHANGE_AUTHOR_EMAIL}"
    sh "echo ${env.CHANGE_AUTHOR}"
    sh "echo ${env.CHANGE_FORK}"
    sh "echo ${env.CHANGE_TARGET}"
    sh "echo ${env.BRANCH_NAME}"
    sh "echo ${env.TAG_NAME}"
    sh "echo ${env.GIT_BRANCH}"
    sh "echo ${env.GIT_LOCAL_BRANCH}"
}
