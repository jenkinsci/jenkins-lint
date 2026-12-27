// Safe for the shell, but the process arguments show it.
node {
    withCredentials([string(credentialsId: 'pin', variable: 'PIN')]) {
        sh "unlock ${PIN.toInteger()}"
        sh "unlock ${PIN as Integer}"
        sh "unlock ${URLEncoder.encode(PIN, 'UTF-8')}"
    }
}
