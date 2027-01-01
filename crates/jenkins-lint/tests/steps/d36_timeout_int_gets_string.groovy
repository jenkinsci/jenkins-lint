pipeline {
  agent any
  stages {
    stage('A') {
      steps {
        timeout(time: '60') { echo 'x' }
      }
    }
  }
}
