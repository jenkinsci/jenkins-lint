pipeline {
    agent any
    parameters {
        choice(name: 'ACTION', choices: ['plan', 'apply'])
    }
    stages {
        stage('Destroy') {
            // jenkins-lint: ignore[constant-condition] off until the new cluster is up
            when { expression { params.ACTION == 'destroy' } }
            steps { sh 'terraform destroy' }
        }
    }
}
