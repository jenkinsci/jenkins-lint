pipeline {
    agent any
    environment {
        IMAGE_TAG = "${env.BUILD_NUMBER}"
        CMD = 'make test'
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
                '''
            }
        }
    }
}
