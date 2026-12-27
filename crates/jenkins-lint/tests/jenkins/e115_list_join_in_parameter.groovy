pipeline {
    agent any
    parameters {
        choice(name: 'ENV', choices: ['a', 'b'].join('\n'))
    }
    stages {
        stage('S') {
            steps {
                echo 'hi'
            }
        }
    }
}
