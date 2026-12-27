import com.my-company.Tools

pipeline {
    agent any
    stages {
        stage('S') {
            steps {
                script {
                    echo 'a'
                }
            }
        }
    }
}
