pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        withCredentials('x') { echo 'x' }
      }
    }
  }
}
