pipeline {
    agent any
    environment {
        NPM_TOKEN = credentials('npm')
        IMAGE_TAG = "${env.BUILD_NUMBER}"
    }
    stages {
        stage('Publish') {
            steps {
                // npm and sed read these themselves.
                sh '''
                    echo '//registry.npmjs.org/:_authToken=${NPM_TOKEN}' > .npmrc
                    sed -i 's|${IMAGE_TAG}|latest|g' deployment.yaml
                '''
            }
        }
    }
}
