def call(String kind) {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        switch (kind) {
            case 'a':
                sh "switch ${TOKEN}"
                break
            default:
                return sh(script: "return ${TOKEN}", returnStdout: true)
        }
        if (sh(script: "if ${TOKEN}", returnStatus: true) == 0) {
            echo 'ok'
        }
        while (sh(script: "while ${TOKEN}", returnStatus: true) != 0) {
            sleep 1
        }
        for (line in sh(script: "for ${TOKEN}", returnStdout: true).split()) {
            echo line
        }
    }
}
