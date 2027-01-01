pipeline {
    agent any
    parameters {
        strng(name: 'A', defaultValue: 'x')
        booleanParm(name: 'B', defaultValue: true)
        choices(name: 'C', choices: ['a', 'b'])
    }
    stages {
        stage('Build') {
            steps {
                echo 'x'
            }
        }
    }
}
