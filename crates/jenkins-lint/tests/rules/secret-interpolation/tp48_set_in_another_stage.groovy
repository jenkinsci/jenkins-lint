// Without def, cmd is a variable of the whole build.
node {
    withCredentials([string(credentialsId: 'token', variable: 'TOKEN')]) {
        stage('Prepare') { cmd = "deploy --token ${TOKEN}" }
        stage('Deploy') { sh cmd }
    }
}
