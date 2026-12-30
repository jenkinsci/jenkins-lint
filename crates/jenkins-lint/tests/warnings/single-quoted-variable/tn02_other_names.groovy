pipeline {
    agent any
    parameters {
        string(name: 'VERSION', defaultValue: '1.0')
    }
    stages {
        stage('Report') {
            steps {
                sh '''
                    awk '{print $1}' sizes.txt
                    grep -c '$' sizes.txt
                    echo '$PATH'
                    echo '$VERSIONS' '${VERSION:-1}' '$version'
                '''
            }
        }
    }
}
