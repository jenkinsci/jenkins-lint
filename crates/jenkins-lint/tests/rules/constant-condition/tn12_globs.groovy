pipeline {
    agent any
    stages {
        stage('Build') {
            when {
                anyOf {
                    branch 'v1.*'
                    branch '*.*'
                    branch 'release/*'
                    branch 'a*/feature.*'
                    branch 'fix(core)'
                    branch 'a|b'
                    branch 'a)b|c'
                }
            }
            steps {
                sh 'make'
            }
        }
    }
}
