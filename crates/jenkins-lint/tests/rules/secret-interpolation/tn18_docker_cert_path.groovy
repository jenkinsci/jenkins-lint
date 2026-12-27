// dockerCert sets the directory of the certificate, not the secret.
node {
    withCredentials([dockerCert(credentialsId: 'docker', variable: 'DOCKER_CERT_PATH')]) {
        sh "docker --tlscacert ${DOCKER_CERT_PATH}/ca.pem ps"
    }
}
