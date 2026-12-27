node {
    withCredentials([string(credentialsId: 'c', variable: 'TOKEN')]) {
        // jenkins-lint: ignore[secret-interpolation] two lines above
        echo 'login'
        sh "curl -u ${TOKEN} https://example.com"
        // jenkins-lint: ignore[secret-interpolation] on the line below

        // jenkins-lint: ignore[script-injection] another rule
        sh "curl -u ${TOKEN} https://example.com"
        // jenkins-lint: secret-interpolation without ignore
        sh "curl -u ${TOKEN} https://example.com"
    }
}
