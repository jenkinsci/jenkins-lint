pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        sh 'a', returnStdout: true
      }
    }
  }
}
