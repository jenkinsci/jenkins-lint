pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        cleanWs 'x'
      }
    }
  }
}
