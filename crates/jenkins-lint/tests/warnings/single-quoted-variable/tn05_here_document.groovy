pipeline {
    agent any
    environment {
        API_ORIGIN = 'https://example.com'
    }
    stages {
        stage('Config') {
            steps {
                // The shell fills in a here-document whatever the quotes.
                sh '''
                    cat > config.yaml <<EOF
apiOrigin: '${API_ORIGIN}'
EOF
                '''
            }
        }
    }
}
