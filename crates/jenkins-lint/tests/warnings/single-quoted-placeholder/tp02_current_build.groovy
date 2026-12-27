// Not an environment variable: withEnv, read the way each step reads one.
node {
    sh 'echo ${currentBuild.result}'
    bat 'echo ${currentBuild.result}'
    pwsh 'echo ${currentBuild.result}'
    powershell 'echo ${params.P}'
}
