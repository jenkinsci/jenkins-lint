pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        sh script: 'x', a: 1, b: 2
      }
    }
  }
}
