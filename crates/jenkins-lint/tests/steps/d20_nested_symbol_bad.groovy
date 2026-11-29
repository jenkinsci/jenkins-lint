pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        withCredentials([string(credentialsId: 'c', variable: 'V', bogus: 1)]) { echo 'x' }
      }
    }
  }
}
