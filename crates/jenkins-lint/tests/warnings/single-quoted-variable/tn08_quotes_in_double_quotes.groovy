pipeline {
    agent any
    parameters {
        string(name: 'VERSION', defaultValue: '1.0')
    }
    stages {
        stage('Deploy') {
            steps {
                // The inner double quotes are those of the command substitution.
                sh '''echo "$(basename "'$VERSION'")"'''
                sh '''echo "$((1 + 2)) '$VERSION'"'''
            }
        }
    }
}
