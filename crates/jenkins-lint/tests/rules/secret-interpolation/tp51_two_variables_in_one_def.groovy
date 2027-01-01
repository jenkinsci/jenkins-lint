node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        def token = TOKEN, target = 'prod'
        sh "deploy --token ${token} ${target}"
        def region = 'eu', copy = token
        sh "deploy --token ${copy} ${region}"
        sh "show ${target} ${region}"
    }
}
