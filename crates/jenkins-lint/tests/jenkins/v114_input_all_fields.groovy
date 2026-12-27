pipeline {
    agent any
    stages {
        stage('A') {
            input {
                message 'a'
                id 'i'
                ok 'o'
                submitter 's'
                submitterParameter 'p'
                parameters {
                    string(name: 'N', defaultValue: 'd', description: 'e')
                }
            }
            steps {
                echo 'a'
            }
        }
    }
}
