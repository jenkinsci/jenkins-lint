properties([parameters([string(name: 'VERSION')])])
node {
    // The first one is text in double quotes.
    sh '''echo "version '$VERSION'" && ./deploy.sh '$VERSION' '''
    sh """
        ./deploy.sh '\${VERSION}' "\$VERSION"
    """
    env.TARGET = 'prod'
    sh(returnStdout: true, script: './deploy.sh \'$TARGET\'')
}
