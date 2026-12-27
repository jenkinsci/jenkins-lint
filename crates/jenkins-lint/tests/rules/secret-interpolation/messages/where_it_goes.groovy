node {
    withCredentials([usernamePassword(credentialsId: 'c', usernameVariable: 'USER_NAME', passwordVariable: 'PASS')]) {
        sh "curl -u ${USER_NAME}:${PASS} https://example.com"
        bat "curl -u ${PASS} https://example.com"
        powershell "curl -u ${PASS} https://example.com"
        pwsh "curl -u ${PASS} https://example.com"
        docker.build('app', "--build-arg PASS=${PASS} .")
        docker.image('app').run("-e PASS=${PASS}")
        docker.image('app').withRun("-e PASS=${PASS}") {
        }
        echo "password: ${PASS}"
    }
}
