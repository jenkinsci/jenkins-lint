pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        sh([script: 'ls', returnStdout: true])
        sleep "${env.WAIT}"
        timeout(time: "${env.LIMIT}", unit: 'MINUTES') {
          echo([1, 2])
          echo(message: [a: 1])
          echo 1.5
        }
      }
    }
  }
}
