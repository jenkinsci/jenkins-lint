pipeline {
    agent any
    parameters {
        string(name: 'VERSION', defaultValue: '1.0')
    }
    stages {
        stage('Deploy') {
            steps {
                sh './deploy.sh --version "$VERSION"'
                sh "./deploy.sh --version \"\$VERSION\""
                // Single quotes inside double quotes are text.
                sh '''curl -d "{\\"version\\": \\"'$VERSION'\\"}" https://example.com'''
                sh '''echo "version is '$VERSION'"'''
                // Groovy fills this one in.
                sh "./deploy.sh --version '${VERSION}'"
                sh './deploy.sh --version $VERSION # not \'$VERSION\''
                sh './deploy.sh --version \\\'$VERSION\\\''
            }
        }
    }
}
