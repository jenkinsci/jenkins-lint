pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        sh returnStdout: true
      }
    }
  }
}
