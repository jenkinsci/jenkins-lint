node {
    checkout scm
    step([$class: 'GhprbPullRequestMerge', mergeComment: 'merged'])
}
