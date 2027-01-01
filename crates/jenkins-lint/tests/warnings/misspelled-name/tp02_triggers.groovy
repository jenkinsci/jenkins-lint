pipeline {
    agent any
    triggers {
        crn('H 1 * * *')
        pollScm('H/5 * * * *')
        upstrem(upstreamProjects: 'a', threshold: hudson.model.Result.SUCCESS)
        githubPullRequest()
        corn('H 2 * * *')
        gitlabs(triggerOnPush: true)
    }
    stages {
        stage('Build') {
            steps {
                echo 'x'
            }
        }
    }
}
