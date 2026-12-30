pipeline {
    agent any
    parameters {
        string(name: 'VERSION', defaultValue: '1.0')
    }
    stages {
        stage('Deploy') {
            steps {
                // jenkins-lint: ignore[single-quoted-variable] the template wants the name
                sh './render.sh \'$VERSION\''
                // jenkins-lint: ignore[single-quoted-variable]
                sh '''
                    ./render.sh '$VERSION'
                '''
            }
        }
    }
}
