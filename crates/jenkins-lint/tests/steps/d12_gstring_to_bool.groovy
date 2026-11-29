pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        sh script: 'x', returnStdout: "${env.X}"
      }
    }
  }
}
