node {
    agent { docker { image 'maven' } }
    stage('Build') {
        environment {
            A = '1'
        }
        steps {
            sh 'make'
        }
        when { branch 'main' }
    }
    post {
        always { echo 'done' }
    }
}
