node {
    withCredentials([usernamePassword(credentialsId: 'c', usernameVariable: 'USER_NAME', passwordVariable: 'PASS')]) {
        echo "login as ${USER_NAME}"
    }
}
