pipeline {
    agent any
    parameters {
        booleanParam(name: 'SKIP_TESTS', defaultValue: false)
        choice(name: 'MODE', choices: ['fast', 'full'])
    }
    stages {
        stage('Test') {
            when { not { equals expected: 'true', actual: params.SKIP_TESTS } }
            steps { sh 'make test' }
        }
        stage('Full') {
            when { equals expected: 'complete', actual: params.MODE }
            steps { sh 'make full' }
        }
    }
}
