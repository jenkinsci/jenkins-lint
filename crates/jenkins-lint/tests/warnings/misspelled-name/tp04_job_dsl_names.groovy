pipeline {
    agent any
    parameters {
        stringParam(name: 'A', defaultValue: 'x')
        choiceParam(name: 'C', choices: ['a', 'b'])
    }
    stages {
        stage('Build') {
            steps {
                echo 'x'
            }
        }
    }
}
