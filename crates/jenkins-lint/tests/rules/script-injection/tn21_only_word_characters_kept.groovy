node {
    sh "docker tag app app:${env.CHANGE_BRANCH.replaceAll(/\W/, '-')}"
    sh "docker tag app app:${env.CHANGE_BRANCH.replaceAll('[\\W]+', '-')}"
}
