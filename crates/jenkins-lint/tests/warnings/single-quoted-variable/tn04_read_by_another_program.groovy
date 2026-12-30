pipeline {
    agent any
    environment {
        IMAGE_TAG = "${env.BUILD_NUMBER}"
        CMD = 'make test'
        NPM_TOKEN = credentials('npm')
    }
    stages {
        stage('Deploy') {
            steps {
                sh '''
                    envsubst '${IMAGE_TAG}' < deployment.tpl > deployment.yaml
                    jq --arg IMAGE_TAG "$IMAGE_TAG" '$IMAGE_TAG' tags.json
                    bash -c '$CMD'
                    docker exec app sh -c '$CMD'
                    ssh deploy@example.com '$CMD'
                    trap '$CMD' EXIT
                    npm config set //registry.npmjs.org/:_authToken '${NPM_TOKEN}'
                    make push TAG='${IMAGE_TAG}'
                '''
            }
        }
    }
}
