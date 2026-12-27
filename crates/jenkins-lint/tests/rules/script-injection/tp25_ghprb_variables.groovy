// Every variable of the GitHub Pull Request Builder.
node {
    sh "echo ${env.ghprbPullTitle}"
    sh "echo ${env.ghprbPullDescription}"
    sh "echo ${env.ghprbPullLongDescription}"
    sh "echo ${env.ghprbSourceBranch}"
    sh "echo ${env.ghprbActualCommitAuthor}"
    sh "echo ${env.ghprbActualCommitAuthorEmail}"
    sh "echo ${env.ghprbCommentBody}"
    sh "echo ${env.ghprbTriggerAuthor}"
    sh "echo ${env.ghprbTriggerAuthorEmail}"
    sh "echo ${env.ghprbPullAuthorEmail}"
    sh "echo ${env.ghprbPullAuthorLogin}"
    sh "echo ${env.ghprbPullAuthorLoginMention}"
    sh "echo ${env.ghprbTriggerAuthorLogin}"
    sh "echo ${env.ghprbTriggerAuthorLoginMention}"
    sh "echo ${env.ghprbAuthorRepoGitUrl}"
    sh "echo ${env.ghprbTargetBranch}"
}
