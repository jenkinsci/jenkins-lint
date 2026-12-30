node {
    withEnv(['TARGET=prod', "REGION=${region}"]) {
        sh "make deploy TARGET='\$TARGET' REGION='\$REGION'"
    }
    withCredentials([usernamePassword(credentialsId: 'db', usernameVariable: 'DB_USER', passwordVariable: 'DB_PASS'),
                     string(credentialsId: 'token', variable: 'TOKEN')]) {
        sh '''
            docker run -e DB_PASS='$DB_PASS' -e DB_USER='${DB_USER}' app
            curl -H "X-Token: $TOKEN" --data '$TOKEN' https://example.com
        '''
    }
}
