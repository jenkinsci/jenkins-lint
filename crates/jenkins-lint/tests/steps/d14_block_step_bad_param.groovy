pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        timeout(time: 1, bogus: 2) { echo 'x' }
      }
    }
  }
}
