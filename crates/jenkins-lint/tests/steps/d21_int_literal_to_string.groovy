pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        sh script: 5
      }
    }
  }
}
