properties([parameters([string(name: 'TAG'), [$class: 'StringParameterDefinition', name: 'ENV']])])
node {
    sh 'git checkout \'$TAG\''
    sh '''./deploy.sh '$ENV' '''
}
