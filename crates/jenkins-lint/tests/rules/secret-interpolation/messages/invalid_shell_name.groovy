node {
    withCredentials([string(credentialsId: 'k', variable: 'aws-access-key')]) {
        sh "aws configure set aws_access_key_id ${env.'aws-access-key'}"
    }
}
